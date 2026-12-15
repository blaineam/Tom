package com.blainemiller.tom.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.graphics.vector.ImageVector

private val CardShape = RoundedCornerShape(18.dp)

/** A rounded panel with an optional small heading, the building block of every screen. */
@Composable
fun Panel(modifier: Modifier = Modifier, title: String? = null, content: @Composable () -> Unit) {
    Column(
        modifier.fillMaxWidth().background(Palette.panel, CardShape).border(BorderStroke(1.dp, Palette.edge), CardShape).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (title != null) Text(title, style = MaterialTheme.typography.titleMedium, color = Palette.ink, modifier = Modifier.semantics { heading() })
        content()
    }
}

@Composable
fun SectionLabel(text: String) = Text(text, style = MaterialTheme.typography.labelLarge, color = Palette.ink)

@Composable
fun Hint(text: String, modifier: Modifier = Modifier) = Text(text, modifier, style = MaterialTheme.typography.bodySmall, color = Palette.muted)

/** An inline error: icon-free text in the danger colour, announced by TalkBack as a live region. */
@Composable
fun InlineError(text: String, modifier: Modifier = Modifier) =
    Text(
        text, modifier.semantics { contentDescription = "Error: $text" },
        style = MaterialTheme.typography.bodySmall, color = Palette.danger,
    )

@Composable
fun PrimaryButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null, enabled: Boolean = true) {
    Button(
        onClick, modifier.heightIn(min = 52.dp), enabled = enabled, shape = RoundedCornerShape(26.dp),
        colors = ButtonDefaults.buttonColors(containerColor = Palette.accent, contentColor = Palette.onAccent, disabledContainerColor = Palette.panel2, disabledContentColor = Palette.muted),
        contentPadding = PaddingValues(horizontal = 22.dp),
    ) { ButtonContent(icon, text) }
}

@Composable
fun SoftButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null, enabled: Boolean = true) {
    Button(
        onClick, modifier.heightIn(min = 52.dp), enabled = enabled, shape = RoundedCornerShape(26.dp),
        colors = ButtonDefaults.buttonColors(containerColor = Palette.panel2, contentColor = Palette.ink, disabledContainerColor = Palette.panel, disabledContentColor = Palette.muted),
        border = BorderStroke(1.dp, Palette.edge), contentPadding = PaddingValues(horizontal = 20.dp),
    ) { ButtonContent(icon, text) }
}

@Composable
private fun RowScope.ButtonContent(icon: ImageVector?, text: String) {
    if (icon != null) { Icon(icon, null, Modifier.size(20.dp)); Box(Modifier.size(8.dp)) }
    Text(text, style = MaterialTheme.typography.labelLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

/** One choice out of several, as a row of wrapping chips. Each chip is at least 48dp tall. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun <T> ChipPicker(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit, modifier: Modifier = Modifier, color: ((T) -> Color)? = null) {
    FlowRow(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((value, label) in options) {
            val on = value == selected
            val tint = color?.invoke(value) ?: Palette.accent
            Row(
                Modifier.heightIn(min = 48.dp)
                    .background(if (on) tint else Palette.panel2, RoundedCornerShape(24.dp))
                    .border(BorderStroke(1.dp, if (on) tint else Palette.edge), RoundedCornerShape(24.dp))
                    .selectable(selected = on, role = Role.RadioButton, onClick = { onSelect(value) })
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(label, style = MaterialTheme.typography.labelLarge, color = if (on) Palette.onAccent else Palette.ink, maxLines = 1)
            }
        }
    }
}

/** An on/off chip with a check mark when on. */
@Composable
fun ToggleChip(label: String, on: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.heightIn(min = 48.dp)
            .background(if (on) Palette.accent else Palette.panel2, RoundedCornerShape(24.dp))
            .border(BorderStroke(1.dp, if (on) Palette.accent else Palette.edge), RoundedCornerShape(24.dp))
            .toggleable(value = on, role = Role.Switch, onValueChange = onChange)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (on) { Icon(Icons.Filled.Check, null, Modifier.size(18.dp), tint = Palette.onAccent); Box(Modifier.size(6.dp)) }
        Text(label, style = MaterialTheme.typography.labelLarge, color = if (on) Palette.onAccent else Palette.ink)
    }
}

@Composable
fun DialSlider(title: String, valueText: String, value: Float, onChange: (Float) -> Unit, range: ClosedFloatingPointRange<Float>, steps: Int = 0) {
    Column {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(title, style = MaterialTheme.typography.labelLarge, color = Palette.ink)
            Text(valueText, style = MaterialTheme.typography.labelLarge.copy(fontFamily = FontFamily.Monospace), color = Palette.lcdInk)
        }
        TomSlider(value, onChange, range, steps, null, Modifier.heightIn(min = 48.dp).semantics { contentDescription = title; stateDescription = valueText })
    }
}

/** A closed picker that opens a menu: used for key, mode, sound and chords. */
@Composable
fun <T> Dropdown(title: String, options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    val current = options.firstOrNull { it.first == selected }?.second ?: ""
    Column(modifier) {
        Text(title, style = MaterialTheme.typography.bodySmall, color = Palette.muted)
        Box {
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 52.dp).background(Palette.panel2, RoundedCornerShape(12.dp))
                    .border(BorderStroke(1.dp, Palette.edge), RoundedCornerShape(12.dp))
                    .clickable(role = Role.DropdownList) { open = true }
                    .semantics { contentDescription = "$title, $current" }
                    .padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(current, style = MaterialTheme.typography.bodyLarge, color = Palette.ink, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                Icon(Icons.Filled.KeyboardArrowDown, null, tint = Palette.muted)
            }
            DropdownMenu(open, { open = false }, containerColor = Palette.panel2) {
                for ((value, label) in options) {
                    DropdownMenuItem(
                        text = { Text(label, color = if (value == selected) Palette.accent else Palette.ink) },
                        onClick = { onSelect(value); open = false },
                        modifier = Modifier.heightIn(min = 48.dp),
                    )
                }
            }
        }
    }
}

/** A dark "LCD" text field: monospaced green on near-black. */
@Composable
fun LcdField(
    value: String, onValueChange: (String) -> Unit, placeholder: String, modifier: Modifier = Modifier,
    imeAction: ImeAction = ImeAction.Go, onGo: (() -> Unit)? = null, keyboardType: KeyboardType = KeyboardType.Text, label: String? = null,
) {
    TextField(
        value, onValueChange, modifier.fillMaxWidth().heightIn(min = 52.dp).then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier),
        singleLine = true, shape = RoundedCornerShape(12.dp),
        textStyle = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 16.sp),
        placeholder = { Text(placeholder, color = Palette.lcdInk.copy(alpha = 0.45f), fontFamily = FontFamily.Monospace) },
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = keyboardType, imeAction = imeAction),
        keyboardActions = KeyboardActions(onAny = { onGo?.invoke() }),
        colors = TextFieldDefaults.colors(
            focusedContainerColor = Palette.lcd, unfocusedContainerColor = Palette.lcd, disabledContainerColor = Palette.lcd,
            focusedTextColor = Palette.lcdInk, unfocusedTextColor = Palette.lcdInk, cursorColor = Palette.accent,
            focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent, disabledIndicatorColor = Color.Transparent,
        ),
    )
}

@Composable
fun StyleDot(color: Color, size: Int = 10) = Box(Modifier.size(size.dp).background(color, CircleShape))

/** The accent-coloured slider both the dials and the scrub bar use. [value] is the truth; the thumb follows it unless a finger is on it. */
@Composable
fun TomSlider(value: Float, onValueChange: (Float) -> Unit, range: ClosedFloatingPointRange<Float>, steps: Int, onFinished: (() -> Unit)?, modifier: Modifier = Modifier) {
    val colors = SliderDefaults.colors(thumbColor = Palette.accent, activeTrackColor = Palette.accent, inactiveTrackColor = Palette.panel2)
    val interaction = remember { MutableInteractionSource() }
    val state = remember(range, steps) { SliderState(value, steps, range) }
    if (state.value != value) state.value = value
    Slider(
        state, onValueChange, modifier, onValueChangeFinished = onFinished, colors = colors, interactionSource = interaction,
        thumb = { SliderDefaults.Thumb(interaction, colors = colors) },
        track = { SliderDefaults.Track(it, colors = colors) },
    )
}
