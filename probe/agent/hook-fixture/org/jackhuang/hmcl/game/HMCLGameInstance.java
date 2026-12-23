package org.jackhuang.hmcl.game;
import java.nio.file.Path;
import java.util.List;
import org.jackhuang.hmcl.java.JavaRuntime;
public class HMCLGameInstance {
    public LaunchOptions.Builder getLaunchOptions(JavaRuntime r, Path a, Path b, List<String> x, List<String> y, boolean script) {
        return new LaunchOptions.Builder();
    }
    public static void main(String[] args) {
        List<String> agents = new HMCLGameInstance().getLaunchOptions(null,null,null,null,null,false).getJavaAgents();
        if (!agents.equals(List.of("pre-existing", System.getenv("HMCL_STEAM_PRESENCE_AGENT") + "=steam"))) throw new AssertionError(agents);
        System.out.println("HMCL LAUNCH OPTIONS HOOK PASS");
    }
}
