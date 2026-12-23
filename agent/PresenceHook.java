package bridge;

import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.security.ProtectionDomain;
import java.nio.file.*;
import java.util.*;
import jdk.internal.org.objectweb.asm.*;

/** Adds one per-launch agent to HMCL's transient LaunchOptions.Builder. */
public final class PresenceHook {
    private static final String TARGET = "org/jackhuang/hmcl/game/HMCLGameInstance";
    private static final String BUILDER = "org/jackhuang/hmcl/game/LaunchOptions$Builder";
    private static final String DESCRIPTOR = "(Lorg/jackhuang/hmcl/java/JavaRuntime;Ljava/nio/file/Path;Ljava/nio/file/Path;Ljava/util/List;Ljava/util/List;Z)L" + BUILDER + ";";

    public static void install(Instrumentation vm, Path work, String agent) throws Exception {
        // Use the ASM already present in the HMCL JVM; no downloaded runtime dependency.
        vm.redefineModule(Object.class.getModule(), Set.of(),
                Map.of("jdk.internal.org.objectweb.asm", Set.of(PresenceHook.class.getModule())),
                Map.of(), Set.of(), Map.of());
        note(work, "presence-hook", "REGISTERED");
        vm.addTransformer(new ClassFileTransformer() {
            @Override public byte[] transform(ClassLoader loader, String name, Class<?> type,
                    ProtectionDomain protectionDomain, byte[] bytes) {
                if (!TARGET.equals(name)) return null;
                try {
                    note(work, "presence-hook", "TARGET_SEEN");
                    ClassReader reader = new ClassReader(bytes);
                    ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
                    boolean[] found = {false};
                    reader.accept(new ClassVisitor(Opcodes.ASM8, writer) {
                        @Override public MethodVisitor visitMethod(int access, String method, String desc, String signature, String[] exceptions) {
                            MethodVisitor next = super.visitMethod(access, method, desc, signature, exceptions);
                            if (!method.equals("getLaunchOptions") || !desc.equals(DESCRIPTOR)) return next;
                            found[0] = true;
                            return new MethodVisitor(Opcodes.ASM8, next) {
                                @Override public void visitCode() {
                                    super.visitCode();
                                    // Copy the transient incoming list (HMCL's LauncherHelper passes
                                    // it to LaunchOptions.Builder.setJavaAgents). No resource lookup
                                    // or dependency on the builder's classloader at transform time.
                                    super.visitTypeInsn(Opcodes.NEW, "java/util/ArrayList");
                                    super.visitInsn(Opcodes.DUP);
                                    super.visitVarInsn(Opcodes.ALOAD, 4);
                                    super.visitMethodInsn(Opcodes.INVOKESPECIAL, "java/util/ArrayList", "<init>(Ljava/util/Collection;)V", false);
                                    super.visitInsn(Opcodes.DUP);
                                    super.visitLdcInsn(agent + "=steam:" + work);
                                    super.visitMethodInsn(Opcodes.INVOKEVIRTUAL, "java/util/ArrayList", "add", "(Ljava/lang/Object;)Z", false);
                                    super.visitInsn(Opcodes.POP);
                                    super.visitVarInsn(Opcodes.ASTORE, 4);
                                }
                            };
                        }
                    }, 0);
                    if (!found[0]) { note(work, "presence-hook", "SIGNATURE_MISMATCH"); return null; }
                    note(work, "presence-hook", "INSTALLED");
                    return writer.toByteArray();
                } catch (Throwable ex) {
                    note(work, "presence-hook", "ERROR_" + ex.getClass().getSimpleName());
                    return null; // preserve original game launch if unsupported
                }
            }
        });
    }

    private static void note(Path dir, String name, String value) {
        try { Files.writeString(dir.resolve(name), value); } catch (Exception ignored) {}
    }
}
