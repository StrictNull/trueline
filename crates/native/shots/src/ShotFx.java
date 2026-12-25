// javac with the JavaFX jars, then: java -Dglass.taskbarApplication=false ShotFx <folder> <folder with Inter .ttf files>
import java.io.File;
import javafx.application.Platform;
import javafx.collections.ListChangeListener;
import javafx.css.CssParser;
import javafx.embed.swing.SwingFXUtils;
import javafx.geometry.Insets;
import javafx.geometry.Pos;
import javafx.scene.Scene;
import javafx.scene.SnapshotParameters;
import javafx.scene.control.Button;
import javafx.scene.control.CheckBox;
import javafx.scene.control.Label;
import javafx.scene.control.TextField;
import javafx.scene.layout.HBox;
import javafx.scene.layout.StackPane;
import javafx.scene.layout.VBox;
import javafx.scene.text.Font;
import javafx.scene.transform.Transform;
import javax.imageio.ImageIO;
import trueline.Trueline;

public class ShotFx {
    static Label text(String text, String style) {
        Label label = new Label(text);
        label.getStyleClass().add(style);
        return label;
    }

    static StackPane inviteScreen() {
        Label supporting = text("They get an email with a link to their ticket.", "type-body-sm");
        supporting.setStyle("-fx-text-fill: -trueline-color-text-muted;");
        VBox intro = new VBox(Trueline.SPACE_STACK_SM, text("Invite a guest", "type-title-md"), supporting);

        TextField email = new TextField("ada@example.com");
        Label label = text("Email", "type-label-md");
        label.setLabelFor(email);
        VBox field = new VBox(Trueline.SPACE_STACK_SM, label, email);

        CheckBox remind = new CheckBox("Remind them the day before");
        remind.setSelected(true);

        Button cancel = new Button("Cancel");
        Button send = new Button("Send invitation");
        send.setDefaultButton(true);
        HBox actions = new HBox(Trueline.SPACE_INLINE_MD, cancel, send);
        actions.setAlignment(Pos.CENTER_RIGHT);
        VBox.setMargin(actions, new Insets(Trueline.SPACE_STACK_SM, 0, 0, 0));

        VBox card = new VBox(Trueline.SPACE_STACK_MD, intro, field, remind, actions);
        card.getStyleClass().add("card");
        card.setMaxSize(400, VBox.USE_PREF_SIZE);
        return new StackPane(card);
    }

    public static void main(String[] args) {
        CssParser.errorsProperty().addListener((ListChangeListener<CssParser.ParseError>) change -> {
            while (change.next()) {
                change.getAddedSubList().forEach(error -> System.err.println("CSS: " + error));
            }
        });
        Platform.startup(() -> {
            try {
                for (String weight : new String[] {"Regular", "Medium", "SemiBold", "Bold"}) {
                    Font.loadFont(new File(args[1], "Inter-" + weight + ".ttf").toURI().toString(), 14);
                }
                for (boolean dark : new boolean[] {false, true}) {
                    Scene scene = new Scene(inviteScreen(), 480, 400);
                    Trueline.apply(scene, dark, false, false);
                    SnapshotParameters twice = new SnapshotParameters();
                    twice.setTransform(Transform.scale(2, 2));
                    var image = SwingFXUtils.fromFXImage(scene.getRoot().snapshot(twice, null), null);
                    ImageIO.write(image, "png", new File(args[0], "javafx-" + (dark ? "dark" : "light") + ".png"));
                }
            } catch (java.io.IOException e) {
                throw new java.io.UncheckedIOException(e);
            } finally {
                // Not before the toolkit has finished starting.
                Platform.runLater(Platform::exit);
            }
        });
    }
}
