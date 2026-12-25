// javac with the FlatLaf jar, then: java -Djava.awt.headless=true ShotSwing <folder> <folder with Inter .ttf files>
// The folder with the generated trueline package is on the class path.
import com.formdev.flatlaf.FlatDarkLaf;
import com.formdev.flatlaf.FlatLaf;
import com.formdev.flatlaf.FlatLightLaf;
import java.awt.Component;
import java.awt.Container;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.GraphicsEnvironment;
import java.awt.GridBagLayout;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.ImageIO;
import javax.swing.Box;
import javax.swing.BoxLayout;
import javax.swing.JButton;
import javax.swing.JCheckBox;
import javax.swing.JComponent;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JTextField;
import javax.swing.UIManager;

public class ShotSwing {
    static <T extends JComponent> T styled(T component, String classes) {
        component.putClientProperty("FlatLaf.styleClass", classes);
        component.setAlignmentX(Component.LEFT_ALIGNMENT);
        if (component instanceof JLabel) {
            // Text is measured at 1x here and drawn at 2x, so it needs some room.
            component.setMaximumSize(new Dimension(Short.MAX_VALUE, component.getPreferredSize().height));
        }
        return component;
    }

    static Component space(String token) {
        return Box.createRigidArea(new Dimension(0, UIManager.getInt("Trueline.space." + token)));
    }

    static JPanel inviteScreen() {
        JPanel card = styled(new JPanel(), "card");
        card.setLayout(new BoxLayout(card, BoxLayout.Y_AXIS));
        card.add(styled(new JLabel("Invite a guest"), "type-title-md"));
        card.add(space("stack.sm"));
        card.add(styled(new JLabel("They get an email with a link to their ticket."), "type-body-sm muted"));
        card.add(space("stack.md"));

        JLabel label = styled(new JLabel("Email"), "type-label-md");
        JTextField email = styled(new JTextField("ada@example.com"), "");
        label.setLabelFor(email);
        card.add(label);
        card.add(space("stack.sm"));
        card.add(email);
        card.add(space("stack.md"));

        JCheckBox remind = styled(new JCheckBox("Remind them the day before", true), "");
        remind.setOpaque(false);
        card.add(remind);
        card.add(space("stack.md"));

        JPanel actions = styled(new JPanel(new FlowLayout(FlowLayout.TRAILING, 0, 0)), "");
        actions.setOpaque(false);
        actions.add(new JButton("Cancel"));
        actions.add(Box.createHorizontalStrut(UIManager.getInt("Trueline.space.inline.md")));
        actions.add(styled(new JButton("Send invitation"), "primary"));
        card.add(actions);
        card.setPreferredSize(new Dimension(400, card.getPreferredSize().height));

        JPanel page = new JPanel(new GridBagLayout());
        page.add(card);
        return page;
    }

    static void layout(Component component) {
        component.doLayout();
        if (component instanceof Container container) {
            for (Component child : container.getComponents()) {
                layout(child);
            }
        }
    }

    static BufferedImage paint(JComponent page, int width, int height) {
        page.setSize(width, height);
        layout(page);
        BufferedImage image = new BufferedImage(width * 2, height * 2, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = image.createGraphics();
        g.scale(2, 2);
        g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
        g.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON);
        page.paint(g);
        g.dispose();
        return image;
    }

    public static void main(String[] args) throws Exception {
        for (String weight : new String[] {"Regular", "Medium", "SemiBold", "Bold"}) {
            Font font = Font.createFont(Font.TRUETYPE_FONT, new File(args[1], "Inter-" + weight + ".ttf"));
            GraphicsEnvironment.getLocalGraphicsEnvironment().registerFont(font);
        }
        FlatLaf.registerCustomDefaultsSource("trueline");
        for (boolean dark : new boolean[] {false, true}) {
            FlatLaf.setup(dark ? new FlatDarkLaf() : new FlatLightLaf());
            ImageIO.write(paint(inviteScreen(), 480, 400), "png", new File(args[0], "swing-" + (dark ? "dark" : "light") + ".png"));
        }
    }
}
