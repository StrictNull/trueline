// kotlinc Trueline.kt Shot.kt with the Compose compiler plugin, then: java ShotKt <folder> <folder with Inter .ttf files>
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.platform.Font
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import java.io.File
import org.jetbrains.skia.EncodedImageFormat
import trueline.Trueline
import trueline.TruelineActionColors
import trueline.TruelineFonts
import trueline.TruelineTheme
import trueline.truelineShadow

@Composable
fun ActionButton(label: String, colors: TruelineActionColors) {
    Button(
        onClick = {},
        modifier = Modifier.height(Trueline.size.control.md),
        shape = RoundedCornerShape(Trueline.radius.control),
        colors = ButtonDefaults.buttonColors(colors.bg, colors.fg),
        border = BorderStroke(Trueline.border.width.thin, colors.border),
        contentPadding = PaddingValues(horizontal = Trueline.space.inset.md),
    ) { Text(label) }
}

@Composable
fun InviteScreen() {
    val card = RoundedCornerShape(Trueline.radius.card)
    val control = RoundedCornerShape(Trueline.radius.control)
    Box(Modifier.fillMaxSize().background(Trueline.color.surface.page), Alignment.Center) {
        Column(
            Modifier.width(400.dp)
                .truelineShadow(Trueline.shadow.raised, card)
                .background(Trueline.color.surface.raised, card)
                .border(Trueline.border.width.thin, Trueline.color.border.default, card)
                .padding(Trueline.space.inset.card),
            Arrangement.spacedBy(Trueline.space.stack.md),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(Trueline.space.stack.sm)) {
                Text("Invite a guest", style = Trueline.type.title.md, color = Trueline.color.text.onRaised)
                Text("They get an email with a link to their ticket.", style = Trueline.type.body.sm, color = Trueline.color.text.muted)
            }
            Column(verticalArrangement = Arrangement.spacedBy(Trueline.space.stack.sm)) {
                Text("Email", style = Trueline.type.label.md, color = Trueline.color.text.onRaised)
                BasicTextField(
                    value = "ada@example.com",
                    onValueChange = {},
                    modifier = Modifier.fillMaxWidth().height(Trueline.size.control.md)
                        .background(Trueline.color.surface.field, control)
                        .border(Trueline.border.width.thin, Trueline.color.border.control, control)
                        .padding(horizontal = Trueline.space.inset.md),
                    textStyle = Trueline.type.body.sm.copy(color = Trueline.color.text.default),
                    cursorBrush = SolidColor(Trueline.color.focus.ring),
                    decorationBox = { field -> Box(contentAlignment = Alignment.CenterStart) { field() } },
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Trueline.space.inline.md)) {
                // Material keeps 48 dp around small controls for touch. This is a desktop screen.
                CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 0.dp) {
                    Checkbox(checked = true, onCheckedChange = {}, Modifier.size(20.dp))
                }
                Text("Remind them the day before", style = Trueline.type.label.md, color = Trueline.color.text.onRaised)
            }
            Row(
                Modifier.fillMaxWidth().padding(top = Trueline.space.stack.sm),
                Arrangement.spacedBy(Trueline.space.inline.md, Alignment.End),
            ) {
                ActionButton("Cancel", Trueline.color.action.secondary)
                ActionButton("Send invitation", Trueline.color.action.primary)
            }
        }
    }
}

fun main(args: Array<String>) {
    val inter = FontFamily(
        listOf("Regular" to FontWeight.Normal, "Medium" to FontWeight.Medium, "SemiBold" to FontWeight.SemiBold, "Bold" to FontWeight.Bold)
            .map { (name, weight) -> Font(File(args[1], "Inter-$name.ttf"), weight) },
    )
    for (dark in listOf(false, true)) {
        val scene = ImageComposeScene(960, 800, Density(2f)) {
            TruelineTheme(darkTheme = dark, fonts = TruelineFonts(sans = inter)) { InviteScreen() }
        }
        scene.render()
        // A second later, when the checkbox has finished its animation.
        val image = scene.render(1_000_000_000)
        File(args[0], "compose-${if (dark) "dark" else "light"}.png").writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
        scene.close()
    }
}
