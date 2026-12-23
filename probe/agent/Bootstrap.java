package presence;

import java.lang.instrument.Instrumentation;
import java.lang.management.ManagementFactory;
import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.atomic.AtomicBoolean;

public final class Bootstrap {
    private static final AtomicBoolean STARTED = new AtomicBoolean();
    public static void premain(String args, Instrumentation vm) {
        try {
            String scope = args != null && args.startsWith("steam:") ? args.substring(6) : System.getenv("HMCL_STEAM_PRESENCE_DIR");
            String version = System.getProperty("java.specification.version", "1.8");
            if (scope != null && !(args != null && args.startsWith("steam")) && System.getProperty("minecraft.launcher.brand") == null) return;
            if (version.startsWith("1.") || Integer.parseInt(version) < 17) {
                note(scope, "JAVA_UNSUPPORTED_" + version);
                return;
            }
            if (STARTED.compareAndSet(false, true)) {
                note(scope, "PREMAIN_JAVA_" + version);
                Class.forName("presence.Presence").getMethod("premain", String.class, Instrumentation.class).invoke(null, args, vm);
            }
        } catch (Throwable e) {
            note(args != null && args.startsWith("steam:") ? args.substring(6) : System.getenv("HMCL_STEAM_PRESENCE_DIR"), "BOOTSTRAP_ERROR_" + e.getClass().getSimpleName());
        }
    }
    private static void note(String scope, String value) {
        if (scope == null) return;
        try {
            String pid = ManagementFactory.getRuntimeMXBean().getName().split("@")[0];
            if (pid.matches("[0-9]+")) Files.write(Paths.get(scope, pid + ".bootstrap"), value.getBytes(StandardCharsets.UTF_8));
        } catch (Throwable ignored) {}
    }
}
