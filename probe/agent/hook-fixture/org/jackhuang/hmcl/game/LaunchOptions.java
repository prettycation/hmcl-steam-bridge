package org.jackhuang.hmcl.game;
import java.util.*;
public class LaunchOptions {
    public static class Builder {
        private final List<String> agents;
        public Builder(List<String> input) { agents = new ArrayList<>(input); }
        public List<String> getJavaAgents() { return agents; }
    }
}
