//! Character styles are resolved in the core along with hit testing. Hosts
//! only choose a monospace font and translate the resulting cells to pixels.
use crate::Theme;
use serde::Serialize;
use unicode_width::UnicodeWidthChar;

/// A role follows the current theme, including the high-contrast palette.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Accent,
    Foreground,
    Muted,
    Positive,
    Warning,
    Error,
}

impl Tone {
    pub fn color(self, t: Theme) -> u32 {
        match self {
            Self::Accent => t.accent,
            Self::Foreground => t.foreground,
            Self::Muted => t.muted,
            Self::Positive => t.positive,
            Self::Warning => t.warning,
            Self::Error => t.error,
        }
    }
}

/// Compact suppresses inline help. Errors, semantic descriptions and physical
/// minimum target sizes take precedence over the density chosen by the author.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Auto,
    /// Single-line form controls get at least two rows. A terminal uses
    /// three to leave a whole row of padding on each side of the text.
    Comfortable,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Highlight {
    Fill,
    #[default]
    Marker,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Border {
    None,
    #[default]
    Single,
    Rounded,
    Double,
    Ascii,
}

impl Border {
    pub(crate) fn edges(self) -> Option<[char; 6]> {
        Some(match self {
            Self::None => return None,
            Self::Single => ['┌', '─', '┐', '│', '└', '┘'],
            Self::Rounded => ['╭', '─', '╮', '│', '╰', '╯'],
            Self::Double => ['╔', '═', '╗', '║', '╚', '╝'],
            Self::Ascii => ['+', '-', '+', '|', '+', '+'],
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchStyle {
    #[default]
    Check,
    OnOff,
    Track,
    Labels {
        on: &'static str,
        off: &'static str,
    },
}

impl SwitchStyle {
    pub const fn labels(on: &'static str, off: &'static str) -> Self {
        Self::Labels { on, off }
    }
    pub(crate) fn display(self, checked: bool, value: &str) -> String {
        let (on, off) = match self {
            Self::Check => return format!("[{}] {value}", if checked { "x" } else { " " }),
            Self::OnOff => ("[ ON ]", "[OFF ]"),
            Self::Track => {
                return format!(
                    "{} {value}",
                    if checked {
                        "━━━●"
                    } else {
                        "●───"
                    }
                );
            }
            Self::Labels { on, off }
                if !on.trim().is_empty()
                    && !off.trim().is_empty()
                    && on != off
                    && !on.contains(char::is_control)
                    && !off.contains(char::is_control) =>
            {
                (on, off)
            }
            Self::Labels { .. } => return Self::Check.display(checked, value),
        };
        if checked { on } else { off }.into()
    }
}

/// Markers used on a fixed track occupy exactly one cell. Invalid choices
/// revert individually to their default. Prefixes have measured widths.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Symbols {
    pub brand: &'static str,
    pub section: &'static str,
    pub focus: char,
    pub modified: char,
    pub invalid: char,
    /// A space omits horizontal rules.
    pub rule: char,
    pub rail: char,
    pub filled: char,
    pub thumb: char,
    pub dropdown: char,
    pub decrease: char,
    pub increase: char,
    pub action: &'static str,
}

impl Default for Symbols {
    fn default() -> Self {
        Self {
            brand: "▚",
            section: "//",
            focus: '>',
            modified: '*',
            invalid: '!',
            rule: '─',
            rail: '─',
            filled: '━',
            thumb: '◆',
            dropdown: '▾',
            decrease: '−',
            increase: '+',
            action: "[ 执行 ]",
        }
    }
}
impl Symbols {
    pub(crate) fn ascii_markers(self) -> bool {
        self.rail.is_ascii() && self.filled.is_ascii() && self.thumb.is_ascii()
    }

    /// Plain ASCII for the chrome. Labels retain the application's language.
    pub fn ascii() -> Self {
        Self {
            brand: "::",
            section: "##",
            rule: '-',
            rail: '-',
            filled: '=',
            thumb: 'O',
            dropdown: 'v',
            decrease: '-',
            action: "[ > ]",
            ..Self::default()
        }
    }

    fn normalized(mut self) -> Self {
        let defaults = Self::default();
        for (value, fallback) in [
            (&mut self.focus, defaults.focus),
            (&mut self.modified, defaults.modified),
            (&mut self.invalid, defaults.invalid),
            (&mut self.rule, defaults.rule),
            (&mut self.rail, defaults.rail),
            (&mut self.filled, defaults.filled),
            (&mut self.thumb, defaults.thumb),
            (&mut self.dropdown, defaults.dropdown),
            (&mut self.decrease, defaults.decrease),
            (&mut self.increase, defaults.increase),
        ] {
            if value.width() != Some(1) || value.is_control() {
                *value = fallback;
            }
        }
        if self.focus.is_whitespace() {
            self.focus = defaults.focus;
        }
        if self.brand.contains(char::is_control) {
            self.brand = defaults.brand;
        }
        if self.section.contains(char::is_control) {
            self.section = defaults.section;
        }
        if self.action.trim().is_empty() || self.action.contains(char::is_control) {
            self.action = defaults.action;
        }
        self
    }
}

/// Page defaults. Use the builder for common changes and struct update syntax
/// for a complete design. Distances are in columns or rows, never pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Style {
    pub border: Border,
    pub symbols: Symbols,
    pub density: Density,
    pub highlight: Highlight,
    pub switches: SwitchStyle,
    pub heading: Tone,
    pub focus: Tone,
    /// Horizontal page margins, inside any centered width limit. None
    /// chooses the responsive default and Fullscreen uses the whole width.
    pub margin: Option<u16>,
    /// Matching space above and below pages and dialogs. None preserves
    /// the host's compact or roomy header convention.
    pub vertical_margin: Option<u16>,
    /// Desired horizontal space outside the brackets of full-width
    /// actions and prompts. The focus marker shares this space.
    pub control_padding: u16,
    /// Label alignment for full-width commands and primary actions.
    pub button_align: crate::Align,
    pub column_gap: u16,
    pub row_gap: u16,
    /// Preferred width of the value column. None adapts to the available
    /// space, the preferred presentation and the value's natural width.
    pub value_width: Option<u16>,
    /// Maximum line length for editing and modal reading.
    pub dialog_width: u16,
    /// Text size in percent of the host's user-scaled default. The real TTY
    /// always respects the cell size configured in the terminal emulator.
    pub text_scale: u16,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            border: Border::Single,
            symbols: Symbols::default(),
            density: Density::Auto,
            highlight: Highlight::Marker,
            switches: SwitchStyle::Check,
            heading: Tone::Muted,
            focus: Tone::Accent,
            margin: None,
            vertical_margin: None,
            control_padding: 1,
            button_align: crate::Align::Center,
            column_gap: 2,
            row_gap: 0,
            value_width: None,
            dialog_width: 62,
            text_scale: 100,
        }
    }
}

impl Style {
    pub fn border(mut self, border: Border) -> Self {
        self.border = border;
        self
    }
    pub fn heading(mut self, tone: Tone) -> Self {
        self.heading = tone;
        self
    }
    pub fn focus(mut self, tone: Tone) -> Self {
        self.focus = tone;
        self
    }
    pub fn highlight(mut self, highlight: Highlight) -> Self {
        self.highlight = highlight;
        self
    }
    pub fn symbols(mut self, symbols: Symbols) -> Self {
        self.symbols = symbols;
        self
    }
    pub fn density(mut self, density: Density) -> Self {
        self.density = density;
        self
    }
    pub fn switches(mut self, switches: SwitchStyle) -> Self {
        self.switches = switches;
        self
    }
    pub fn gap(mut self, columns: u16, rows: u16) -> Self {
        self.column_gap = columns;
        self.row_gap = rows;
        self
    }
    pub fn margin(mut self, cells: u16) -> Self {
        self.margin = Some(cells);
        self
    }
    /// Pin page and dialog margins to a pair of grid distances. Only
    /// compress them when needed for operable controls on tiny viewports.
    pub fn margins(mut self, columns: u16, rows: u16) -> Self {
        self.margin = Some(columns);
        self.vertical_margin = Some(rows);
        self
    }
    /// Keep both ends of a control equally inset. On a focusable row
    /// one column per side is always reserved for a focus indicator.
    pub fn control_padding(mut self, columns: u16) -> Self {
        self.control_padding = columns;
        self
    }
    /// Align action labels inside their frames. Disclosure rows and
    /// editable text keep their leading edge.
    pub fn button_align(mut self, align: crate::Align) -> Self {
        self.button_align = align;
        self
    }
    pub fn value_width(mut self, width: u16) -> Self {
        self.value_width = Some(width);
        self
    }
    pub fn dialog_width(mut self, width: u16) -> Self {
        self.dialog_width = width;
        self
    }
    pub fn text_scale(mut self, percent: u16) -> Self {
        self.text_scale = percent;
        self
    }
    pub(crate) fn normalized(mut self) -> Self {
        self.symbols = self.symbols.normalized();
        self.text_scale = self.text_scale.clamp(75, 200);
        self
    }
}

/// Optional cues for the button, primary and command builders.
/// The complete label remains the accessible name. Value rows opt
/// into splitting the first " · " in "name · value". Ordinary titles
/// containing a middle dot are never split.
#[cfg(feature = "components")]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonCue {
    /// Keep the standard frame even with directional buttons enabled.
    Framed,
    /// Just the label, e.g. the main action on a page.
    Plain,
    /// A decorative glyph before the label. Omitted when space is tight.
    Icon(char),
    /// Return to the previous view.
    Back,
    /// A destination, with a trailing arrow.
    Navigate,
    /// A destination with an end-aligned summary.
    NavigateValue,
    /// A choice dialog, with a trailing down arrow and a popup hint for hosts.
    Menu,
    /// A choice dialog with its current value and the same popup hint.
    MenuValue,
}

/// Presentation hints never change a field's value, role or ID.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct FieldStyle {
    pub tone: Option<Tone>,
    pub switch: Option<SwitchStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button_align: Option<crate::Align>,
    #[cfg(feature = "components")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button_cue: Option<ButtonCue>,
    /// Omit the optional vertical padding of a comfortable field.
    pub compact_height: bool,
    pub bold: bool,
}
impl FieldStyle {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Visual vocabulary shared by built-in controls and component authors.
/// Pairs are [left, right] for frames, [off, on] for choices and meters.
/// Each marker takes one cell. Spaces suppress ink without shrinking targets.
/// All colors follow the current theme. No glyph enters a label or saved value.
///
///     use cellweft_core::prelude::*;
///     let ui = Session::new("demo", "Preferences", vec![Field::text("name", "Name", "", 64)])?
///         .cues(Cues { button: ['<', '>'], ..Cues::ascii() })
///         .field_cues("name", Cues { editor: ['{', '}'], ..Cues::default() })
///         .pointer_feedback(Tone::Foreground, Tone::Positive);
///     # Ok::<(), Reject>(())
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Cues {
    pub button: [char; 2],
    pub disabled: [char; 2],
    pub editor: [char; 2],
    pub choice: [char; 2],
    pub meter: [char; 2],
    pub action: Tone,
    pub selected: Tone,
}

impl Default for Cues {
    fn default() -> Self {
        Self {
            button: ['[', ']'],
            disabled: ['(', ')'],
            editor: ['│', '│'],
            choice: ['○', '◉'],
            meter: ['▪', '■'],
            action: Tone::Accent,
            selected: Tone::Positive,
        }
    }
}

impl Cues {
    pub fn ascii() -> Self {
        Self {
            editor: ['|', '|'],
            choice: ['o', '@'],
            meter: ['.', '#'],
            ..Self::default()
        }
    }

    /// Omit frames, retaining selection, focus and read-only indicators.
    pub fn minimal() -> Self {
        Self {
            button: [' '; 2],
            editor: [' '; 2],
            ..Self::default()
        }
    }

    pub(crate) fn automatic(symbols: Symbols) -> Self {
        if symbols.ascii_markers() {
            Self::ascii()
        } else {
            Self::default()
        }
    }

    pub(crate) fn normalized(mut self) -> Self {
        let d = Self::default();
        for (pair, fallback, distinct) in [
            (&mut self.button, d.button, false),
            (&mut self.disabled, d.disabled, false),
            (&mut self.editor, d.editor, false),
            (&mut self.choice, d.choice, true),
            (&mut self.meter, d.meter, true),
        ] {
            if pair.iter().any(|c| c.width() != Some(1) || c.is_control())
                || distinct && pair[0] == pair[1]
            {
                *pair = fallback;
            }
        }
        self
    }

    /// Compose an unbounded caption for hand-drawn artwork. For tight
    /// rectangles use `Painter::button`, which preserves the closing edge.
    pub fn caption(self, label: &str, disabled: bool) -> String {
        let [left, right] = if disabled { self.disabled } else { self.button };
        format!("{left} {label} {right}")
    }

    pub fn mark(self, selected: bool) -> char {
        self.choice[usize::from(selected)]
    }
}
