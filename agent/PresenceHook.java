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
        vm.addTransformer(new ClassFileTransformer() {
            @Override public byte[] transform(ClassLoader loader, String name, Class<?> type,
                    ProtectionDomain protectionDomain, byte[] bytes) {
                if (!TARGET.equals(name)) return null;
                try {
                    if (!supportsBuilder(loader)) return null;
                    ClassReader reader = new ClassReader(bytes);
                    ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
                    boolean[] found = {false};
                    reader.accept(new ClassVisitor(Opcodes.ASM8, writer) {
                        @Override public MethodVisitor visitMethod(int access, String method, String desc, String signature, String[] exceptions) {
                            MethodVisitor next = super.visitMethod(access, method, desc, signature, exceptions);
                            if (!method.equals("getLaunchOptions") || !desc.equals(DESCRIPTOR)) return next;
                            found[0] = true;
                            return new MethodVisitor(Opcodes.ASM8, next) {
                                @Override public void visitInsn(int op) {
                                    if (op == Opcodes.ARETURN) {
                                        super.visitInsn(Opcodes.DUP);
                                        super.visitMethodInsn(Opcodes.INVOKEVIRTUAL, BUILDER, "getJavaAgents", "()Ljava/util/List;", false);
                                        super.visitLdcInsn(agent + "=steam");
                                        super.visitMethodInsn(Opcodes.INVOKEINTERFACE, "java/util/List", "add", "(Ljava/lang/Object;)Z", true);
                                        super.visitInsn(Opcodes.POP);
                                    }
                                    super.visitInsn(op);
                                }
                            };
                        }
                    }, 0);
                    if (!found[0]) return null;
                    Files.writeString(work.resolve("presence-hook"), "installed");
                    return writer.toByteArray();
                } catch (Throwable ex) {
                    return null; // preserve original game launch if unsupported
                }
            }
        });
    }

    private static boolean supportsBuilder(ClassLoader loader) throws Exception {
        if (loader == null) return false;
        try (var stream = loader.getResourceAsStream(BUILDER + ".class")) {
            if (stream == null) return false;
            boolean[] supported = {false};
            new ClassReader(stream).accept(new ClassVisitor(Opcodes.ASM8) {
                @Override public MethodVisitor visitMethod(int access, String name, String desc, String sig, String[] exceptions) {
                    if (name.equals("getJavaAgents") && desc.equals("()Ljava/util/List;")
                            && (access & Opcodes.ACC_PUBLIC) != 0) supported[0] = true;
                    return null;
                }
            }, ClassReader.SKIP_CODE | ClassReader.SKIP_DEBUG | ClassReader.SKIP_FRAMES);
            return supported[0];
        }
    }
}
