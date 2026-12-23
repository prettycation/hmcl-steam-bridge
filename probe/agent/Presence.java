package presence;

import java.io.*;
import java.lang.instrument.Instrumentation;
import java.lang.reflect.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.*;

/** Read-only client-side sampler. No modification of Minecraft classes. */
public final class Presence {
    private static final String[] NAMED = ("net.minecraft.client.Minecraft,getInstance,level,player,gameMode,hasSingleplayerServer,getPlayerMode,getLevelData,getDifficulty,isHardcore,dimension,location").split(",");
    private static final String[] INTERMEDIARY = ("net.minecraft.class_310,method_1551,field_1687,field_1724,field_1761,method_1496,method_2920,method_28104,method_207,method_152,method_27983,method_29177").split(",");
    private static final String[] SRG = ("net.minecraft.client.Minecraft,m_91087_,f_91073_,f_91074_,f_91072_,m_91091_,m_105295_,m_6106_,m_5472_,m_5466_,m_46472_,m_135782_").split(",");
    private static final Pattern VERSION = Pattern.compile("\"(?:id|name)\"\\s*:\\s*\"([a-zA-Z0-9.+_-]{1,40})\"");
    private static final long PID = ProcessHandle.current().pid();
    private static final String SESSION = UUID.randomUUID().toString();

    public static void premain(String args, Instrumentation vm) {
        Thread worker = new Thread(() -> run(vm, args), "Minecraft Presence");
        worker.setDaemon(true);
        worker.start();
    }

    private static void run(Instrumentation vm, String args) {
        Path file = null;
        Path diagnostic = null;
        try {
            String root = System.getenv("LOCALAPPDATA");
            
            String scope = args != null && args.startsWith("steam:") ? args.substring(6) : System.getenv("HMCL_STEAM_PRESENCE_DIR");
            if (scope == null && root == null) return;
            Path dir = scope == null ? Path.of(root, "HMCL-Steam-Bridge", "PresenceProbe", "live") : Path.of(scope);
            if (scope == null) Files.createDirectories(dir);
            else if (!Files.isDirectory(dir)) return;
            file = dir.resolve(PID + ".state");
            diagnostic = dir.resolve(PID + ".diagnostic");
            note(diagnostic, "WAITING_FOR_CLIENT");
            Path dest = file;
            Runtime.getRuntime().addShutdownHook(new Thread(() -> {
                try { Files.deleteIfExists(dest); } catch (IOException ignored) {}
            }));
            Properties mappings = new Properties();
            try (InputStream in = Presence.class.getResourceAsStream("/mappings.properties")) {
                if (in != null) mappings.load(in);
            }
            Set<String> names = new HashSet<>(List.of(NAMED[0], INTERMEDIARY[0]));
            for (Object v : mappings.values()) names.add(v.toString().split(",")[0]);
            Client client = null;
            // Never guess an obfuscated mapping from the launcher's instance name.
            while (client == null) {
                if (!Files.isDirectory(dir) || Files.exists(dir.resolve("stop"))) return;
                for (Class<?> c : vm.getAllLoadedClasses()) {
                    if (!names.contains(c.getName())) continue;
                    String version = version(c);
                    note(diagnostic, "CLIENT_FOUND_" + version + "_" + c.getName());
                    List<String[]> candidates = new ArrayList<>(List.of(NAMED, INTERMEDIARY, SRG));
                    String map = mappings.getProperty(version);
                    if (map != null) candidates.add(map.split(","));
                    // Unknown or renamed version.json: a unique matching obfuscated
                    // class and exact members is a safe fallback across patch versions.
                    if (map == null) {
                        Set<String> matching = new HashSet<>();
                        for (Object value : mappings.values()) if (value.toString().startsWith(c.getName() + ",")) matching.add(value.toString());
                        if (matching.size() == 1) candidates.add(matching.iterator().next().split(","));
                    }
                    for (String[] row : candidates) {
                        if (!row[0].equals(c.getName())) continue;
                        try {
                            Client candidate = new Client(c, row, version);
                            if (candidate.instance() instanceof Executor) {
                                client = candidate;
                                note(diagnostic, "BOUND_" + version);
                                break;
                            }
                        } catch (ReflectiveOperationException | RuntimeException | LinkageError e) { note(diagnostic, "BIND_ERROR_" + version + "_" + e.getClass().getSimpleName()); }
                    }
                    if (client != null) break;
                }
                if (client == null) Thread.sleep(1500);
            }

            Client selected = client;
            FutureTask<String> pending = null;
            while (true) {
                if (!Files.isDirectory(dir) || Files.exists(dir.resolve("stop"))) return;
                if (pending == null) {
                    pending = new FutureTask<>(selected::sample);
                    ((Executor) selected.instance()).execute(pending);
                }
                try {
                    String snapshot = pending.get(2, TimeUnit.SECONDS);
                    pending = null;
                    String content = "1|" + SESSION + "|" + System.currentTimeMillis() + "|" + selected.version + "|" + snapshot + "\n";
                    Path tmp = dir.resolve(PID + ".tmp");
                    Files.writeString(tmp, content, StandardCharsets.UTF_8);
                    try { Files.move(tmp, dest, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING); note(diagnostic, "SAMPLING_" + selected.version); }
                    catch (IOException e) {
                        note(diagnostic, "HEARTBEAT_WRITE_RETRY_" + e.getClass().getSimpleName());
                        // A concurrent reader can briefly lock the destination on Windows.
                        Files.deleteIfExists(tmp);
                    }
                } catch (TimeoutException ignored) {
                    note(diagnostic, "CLIENT_THREAD_BUSY");
                    // Do not queue more samples if the client thread is busy.
                } catch (ExecutionException e) { note(diagnostic, "SAMPLE_ERROR_" + e.getCause().getClass().getSimpleName()); pending = null; }
                Thread.sleep(1000);
            }
        } catch (Throwable e) {
            note(diagnostic, "AGENT_ERROR_" + e.getClass().getSimpleName());
        } finally {
            if (file != null) try { Files.deleteIfExists(file); } catch (IOException ignored) {}
        }
    }

    private static void note(Path file, String value) {
        if (file == null) return;
        try { Files.writeString(file, value); } catch (IOException ignored) {}
    }

    private static String version(Class<?> c) {
        try (InputStream in = c.getClassLoader().getResourceAsStream("version.json")) {
            if (in != null) {
                Matcher m = VERSION.matcher(new String(in.readNBytes(65536), StandardCharsets.UTF_8));
                if (m.find()) return m.group(1);
            }
        } catch (Exception ignored) {}
        return "unknown";
    }

    private static final class Client {
        final String[] row;
        final String version;
        final Method singleton, single;
        final Field level, player, mode;
        Client(Class<?> type, String[] r, String version) throws ReflectiveOperationException {
            this.row = r;
            this.version = version;
            singleton = type.getMethod(r[1]);
            if (!Modifier.isStatic(singleton.getModifiers()) || singleton.getReturnType() != type) throw new NoSuchMethodException();
            level = type.getField(r[2]);
            player = type.getField(r[3]);
            mode = type.getField(r[4]);
            single = type.getMethod(r[5]);
            if (single.getReturnType() != boolean.class) throw new NoSuchMethodException();
        }
        Object instance() throws ReflectiveOperationException { return singleton.invoke(null); }
        String sample() throws ReflectiveOperationException {
            Object client = instance();
            Object world = level.get(client);
            if (world == null || player.get(client) == null) return "MENU|-|-|-";
            String kind = Boolean.TRUE.equals(single.invoke(client)) ? "SINGLE" : "MULTI";
            String gameMode = enumValue(invoke(mode.get(client), row[6]), "SURVIVAL", "CREATIVE", "ADVENTURE", "SPECTATOR");
            Object data = invoke(world, row[7]);
            String diff = enumValue(invoke(data, row[8]), "PEACEFUL", "EASY", "NORMAL", "HARD");
            if (Boolean.TRUE.equals(invoke(data, row[9]))) diff = "HARDCORE";
            Object key = invoke(world, row[10]);
            Object dimension = invoke(key, row[11]);
            if (dimension == null && row == NAMED) dimension = invoke(key, "identifier");
            String dim = dimension == null ? "-" : switch (dimension.toString()) {
                case "minecraft:overworld" -> "OVERWORLD";
                case "minecraft:the_nether" -> "NETHER";
                case "minecraft:the_end" -> "END";
                default -> "CUSTOM";
            };
            return String.join("|", kind, gameMode, diff, dim);
        }
        private static Object invoke(Object o, String method) {
            if (o == null || method.equals("-")) return null;
            try { return o.getClass().getMethod(method).invoke(o); }
            catch (ReflectiveOperationException | RuntimeException | LinkageError e) { return null; }
        }
        private static String enumValue(Object o, String... allowed) {
            if (o instanceof Enum<?> e && Arrays.asList(allowed).contains(e.name())) return e.name();
            return "-";
        }
    }
}
