package bridge;

import java.lang.instrument.Instrumentation;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import java.util.concurrent.FutureTask;
import java.util.function.Consumer;
import java.util.stream.Stream;
import javax.swing.JOptionPane;
import javax.swing.SwingUtilities;

/** One launch request in HMCL's own JVM. No server or account storage. */
public final class Bridge {
    private static final String PREFIX = "org.jackhuang.hmcl.";
    private final ClassLoader loader;
    private final Method later;
    private final Path work;
    private Object stage;
    private Object repository;

    public static void premain(String args, Instrumentation vm) {
        String dir = System.getenv("HMCL_STEAM_SESSION");
        if (dir == null) return;
        String presence = System.getenv("HMCL_STEAM_PRESENCE_AGENT");
        if (presence != null) {
            try {
                vm.redefineModule(Object.class.getModule(), Set.of(),
                        Map.of("jdk.internal.org.objectweb.asm", Set.of(Bridge.class.getModule())),
                        Map.of(), Set.of(), Map.of());
                Class.forName("bridge.PresenceHook").getMethod("install", Instrumentation.class, Path.class, String.class)
                        .invoke(null, vm, Path.of(dir), presence);
            } catch (Throwable e) {
                try { Files.writeString(Path.of(dir).resolve("presence-hook"), "INSTALL_ERROR_" + e.getClass().getSimpleName()); }
                catch (Exception ignored) {}
            }
        }
        Thread watcher = new Thread(() -> {
            Path work = Path.of(dir);
            try {
                Files.writeString(work.resolve("ready"), "agent");
                for (int n = 0; n < 900; n++) {
                    for (Class<?> c : vm.getAllLoadedClasses()) {
                        if (c.getName().equals(PREFIX + "ui.Controllers")) {
                            new Bridge(c.getClassLoader(), work).run();
                            return;
                        }
                    }
                    Thread.sleep(200);
                }
                throw new IllegalStateException("HMCL startup timed out");
            } catch (Throwable e) {
                while (e.getCause() != null) e = e.getCause();
                // Never serialize exceptions that may contain command lines or account data.
                try { Files.writeString(work.resolve("error"), e.getClass().getName()); }
                catch (Exception ignored) {}
            }
        }, "HMCL Steam Bridge");
        watcher.setDaemon(true);
        watcher.start();
    }

    Bridge(ClassLoader loader, Path work) throws Exception {
        this.loader = loader;
        this.work = work;
        later = Class.forName("javafx.application.Platform", false, loader)
                .getMethod("runLater", Runnable.class);
    }

    private Class<?> type(String name) throws Exception {
        return Class.forName(PREFIX + name, false, loader);
    }

    private Object get(String name, String method) throws Exception {
        return type(name).getMethod(method).invoke(null);
    }

    private static Object call(Object obj, String method) throws Exception {
        return obj.getClass().getMethod(method).invoke(obj);
    }

    private <T> T fx(java.util.concurrent.Callable<T> action) throws Exception {
        var task = new FutureTask<>(action);
        later.invoke(null, task);
        return task.get();
    }

    private void minimize(boolean value) throws Exception {
        stage.getClass().getMethod("setIconified", boolean.class).invoke(stage, value);
    }

    private Map<String,Object> snapshot() throws Exception {
        Object current = get("setting.GameDirectoryManager", "getSelectedRepository");
        if (!(Boolean) call(current, "isLoaded")) return null;
        repository = current;
        var result = new LinkedHashMap<String,Object>();
        try (var stream = (Stream<?>) call(current, "getDisplayInstances")) {
            for (Object instance : stream.toList()) {
                String id = (String) call(call(instance, "getId"), "id");
                result.put(id, instance);
            }
        }
        return result;
    }

    private void run() throws Exception {
        try {
            Map<String,Object> items = null;
            for (int i=0; i<600 && items==null; i++) {
                Thread.sleep(150);
                items = fx(() -> {
                    if (stage == null) {
                        Object candidate = get("ui.Controllers","getStage");
                        if (candidate == null || !(Boolean)call(candidate,"isShowing")) return null;
                        stage = candidate;
                        minimize(true);
                    }
                    return snapshot();
                });
            }
            if (items == null) throw new IllegalStateException();
            String mode = System.getenv("HMCL_STEAM_MODE");
            if ("list".equals(mode)) {
                Files.write(work.resolve("instances.tmp"), items.keySet());
                Files.move(work.resolve("instances.tmp"), work.resolve("instances"));
                fx(() -> get("Launcher","stopApplication"));
                return;
            }
            String requested = System.getenv("HMCL_STEAM_ID");
            if (requested == null && !items.isEmpty()) {
                Object[] names = items.keySet().toArray();
                var pick = new FutureTask<>(() -> (String) JOptionPane.showInputDialog(null,
                        "Choose a Minecraft instance", "Minecraft", JOptionPane.PLAIN_MESSAGE,
                        null, names, names[0]));
                SwingUtilities.invokeAndWait(pick);
                requested = pick.get();
                if (requested == null) {
                    Files.writeString(work.resolve("cancel"), "");
                    fx(() -> get("Launcher","stopApplication"));
                    return;
                }
            }
            final String id = requested;
            Object instance = items.get(id);
            if (instance == null) {
                fx(() -> { minimize(false); return null; });
                SwingUtilities.invokeLater(() -> JOptionPane.showMessageDialog(null,
                        "No matching instance in HMCL's selected game directory. Check HMCL."));
                return;
            }
            fx(() -> {
                if (repository != get("setting.GameDirectoryManager","getSelectedRepository"))
                    throw new IllegalStateException();
                boolean login = get("setting.Accounts","getSelectedAccount") == null;
                if (login) minimize(false);
                // Use the same entry as the Play button, including HMCL's own login and prompts.
                type("ui.instances.Instances").getMethod("launch", type("game.HMCLGameInstance"),
                        Consumer[].class).invoke(null, instance, new Consumer<?>[0]);
                Files.writeString(work.resolve("requested"), login ? "login" : "play");
                return null;
            });
        } catch (Exception e) {
            if (stage != null) fx(() -> { minimize(false); return null; });
            throw e;
        }
    }
}
