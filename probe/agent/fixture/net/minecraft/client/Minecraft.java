package net.minecraft.client;
import java.nio.file.*;
import java.util.concurrent.*;

public class Minecraft implements Executor {
    private static final Minecraft INSTANCE = new Minecraft();
    public World level;
    public Object player;
    public Mode gameMode = new Mode();
    private boolean local;
    private final BlockingQueue<Runnable> tasks = new LinkedBlockingQueue<>();
    public static Minecraft getInstance() { return INSTANCE; }
    public boolean hasSingleplayerServer() { return local; }
    public void execute(Runnable r) { tasks.add(r); }

    public enum Game { SURVIVAL, CREATIVE }
    public enum Difficulty { NORMAL, HARD }
    public static class Mode {
        Game value = Game.SURVIVAL;
        public Game getPlayerMode() { return value; }
    }
    public static class Data {
        Difficulty value = Difficulty.NORMAL;
        public Difficulty getDifficulty() { return value; }
        public boolean isHardcore() { return false; }
    }
    public static class Key {
        public String identifier() { return "minecraft:the_nether"; }
    }
    public static class World {
        Data data = new Data();
        public Data getLevelData() { return data; }
        public Key dimension() { return new Key(); }
    }
    public static void main(String[] args) throws Exception {
        Minecraft m = getInstance();
        Path control = Path.of(args[0]);
        String last = "";
        while(true) {
            Runnable task = m.tasks.poll(100, TimeUnit.MILLISECONDS);
            if(task != null) task.run();
            String next = Files.readString(control).trim();
            if(next.equals(last)) continue;
            last = next;
            switch(next) {
                case "MENU": m.level=null; m.player=null; break;
                case "SINGLE": m.local=true; m.level=new World(); m.player=new Object(); break;
                case "MULTI": m.local=false; m.gameMode.value=Game.CREATIVE; m.level.data.value=Difficulty.HARD; break;
                case "STOP": return;
            }
        }
    }
}
