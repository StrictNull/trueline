// GENERATED

package trueline;

import javafx.animation.Interpolator;
import javafx.collections.ListChangeListener;
import javafx.scene.Parent;
import javafx.scene.Scene;
import javafx.stage.PopupWindow;
import javafx.stage.Window;
import javafx.util.Duration;

/**
 * The stylesheet, its modes, and the numbers that CSS cannot give: spacing between nodes, and motion.
 *
 * <pre>{@code
 * Trueline.apply(scene, Platform.getPreferences().getColorScheme() == ColorScheme.DARK, false, false);
 * new VBox(Trueline.SPACE_STACK_MD);
 * }</pre>
 *
 * Style classes for buttons: {@code primary}, {@code danger} and {@code ghost}. For panels: {@code card}.
 * For text: {@code type-title-md} and the other text styles. Colours are {@code -trueline-color-text-muted} and so on.
 *
 * <p>Load each weight of the font at start, with {@code Font.loadFont}: JavaFX sees them as separate fonts.
 */
public final class Trueline {
    private static final String[] MODES = {"dark", "more-contrast", "compact"};
    private static boolean followsPopups;

    // NUMBERS

    private Trueline() {}

    /** Adds the stylesheet once, and changes the modes of a scene. Call it again when a mode changes. */
    public static void apply(Scene scene, boolean dark, boolean moreContrast, boolean compact) {
        String sheet = Trueline.class.getResource("trueline.css").toExternalForm();
        if (!scene.getStylesheets().contains(sheet)) {
            scene.getStylesheets().add(sheet);
        }
        boolean[] on = {dark, moreContrast, compact};
        for (int i = 0; i < MODES.length; i++) {
            scene.getRoot().getStyleClass().remove(MODES[i]);
            if (on[i]) {
                scene.getRoot().getStyleClass().add(MODES[i]);
            }
        }
        if (!followsPopups) {
            followsPopups = true;
            // Menus and lists open in a window of their own, which does not know the mode.
            Window.getWindows().addListener((ListChangeListener<Window>) change -> {
                while (change.next()) {
                    change.getAddedSubList().forEach(Trueline::copyModes);
                }
            });
        }
    }

    private static void copyModes(Window window) {
        if (window instanceof PopupWindow popup && popup.getOwnerWindow() != null) {
            Parent from = popup.getOwnerWindow().getScene().getRoot();
            Parent to = popup.getScene().getRoot();
            for (String mode : MODES) {
                to.getStyleClass().remove(mode);
                if (from.getStyleClass().contains(mode)) {
                    to.getStyleClass().add(mode);
                }
            }
        }
    }
}
