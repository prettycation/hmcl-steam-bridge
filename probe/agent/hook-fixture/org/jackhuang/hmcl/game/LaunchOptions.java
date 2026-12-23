package org.jackhuang.hmcl.game;
import java.util.*;
public class LaunchOptions {
    public static class Builder {
        private final List<String> agents = new ArrayList<>(List.of("pre-existing"));
        public List<String> getJavaAgents() { return agents; }
    }
}
