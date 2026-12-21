import java.awt.*;
import java.nio.file.*;
import javax.swing.*;

// Windows CI only. This class is built outside the distribution.
public class PickerTest {
    public static void premain(String args) {
        Thread test = new Thread(() -> {
            try {
                for (int attempt = 0; attempt < 300; attempt++) {
                    Thread.sleep(200);
                    SwingUtilities.invokeAndWait(() -> {
                        for (Window window : Window.getWindows()) {
                            if (window instanceof JDialog dialog && dialog.isShowing()
                                    && dialog.getTitle().equals("Minecraft")) {
                                JComboBox<?> combo = find(dialog);
                                if (combo == null || !"BridgeFixture".equals(combo.getSelectedItem()))
                                    throw new AssertionError("Unexpected picker contents");
                                JButton button = dialog.getRootPane().getDefaultButton();
                                if (button == null) throw new AssertionError("Missing OK button");
                                button.doClick();
                                try {
                                    Files.writeString(Path.of(System.getenv("PICKER_RESULT")), "BridgeFixture");
                                } catch (Exception e) { throw new RuntimeException(e); }
                            }
                        }
                    });
                }
            } catch (Exception e) { throw new RuntimeException(e); }
        });
        test.setDaemon(true);
        test.start();
    }

    private static JComboBox<?> find(Container parent) {
        for (Component c : parent.getComponents()) {
            if (c instanceof JComboBox<?> box) return box;
            if (c instanceof Container child) {
                JComboBox<?> box = find(child);
                if (box != null) return box;
            }
        }
        return null;
    }
}
