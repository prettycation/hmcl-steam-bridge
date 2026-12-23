package presence;

import java.lang.instrument.Instrumentation;
import java.util.concurrent.atomic.AtomicBoolean;

/** Java 8 compatible entry point so inherited JVM options never break older Java. */
public final class Bootstrap {
    private static final AtomicBoolean STARTED = new AtomicBoolean();
    public static void premain(String args, Instrumentation vm) {
        try {
            String version = System.getProperty("java.specification.version", "1.8");
            if (version.startsWith("1.") || Integer.parseInt(version) < 17) return;
            // HMCL and its helper JVMs inherit JAVA_TOOL_OPTIONS too. Only the game
            // receives the launcher brand property through HMCL's game arguments.
            if (System.getenv("HMCL_STEAM_PRESENCE_DIR") != null
                    && !"steam".equals(args) && System.getProperty("minecraft.launcher.brand") == null) return;
            if (STARTED.compareAndSet(false, true)) Class.forName("presence.Presence").getMethod("premain", String.class, Instrumentation.class).invoke(null, args, vm);
        } catch (Throwable ignored) {
            // Presence is optional: never abort JVM initialization.
        }
    }
}
