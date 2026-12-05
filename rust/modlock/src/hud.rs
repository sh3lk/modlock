//! hud draws a mod's HUD in the stock HUD's look, from the tokens in theme.
//! Text sets VALVEPulp capitals over a soft shadow, plates and pills hold
//! text over a bright sky, and pips count as the stock round counter does.
//! The roster lists the players down the top right corner. Actions are the
//! game's menu buttons, with its hover and press sounds, and a meter fills
//! toward its value.
//!
//! ```ignore
//! use modlock::{hud, theme};
//! use modlock::ui::*;
//!
//! show(player, ui! {
//!     <panel>
//!         <hud::top_strip heading="Round 2">
//!             <hud::score near={1} far={0} />
//!         </hud::top_strip>
//!         <hud::roster>
//!             <hud::row name="Ann" hero={13} own />
//!         </hud::roster>
//!     </panel>
//! });
//! ```
//!
//! Each component is a function marked #[component], so a mod writes it as a
//! tag, by its path, with the function's parameters as the tag's attributes.

use std::any::Any;
use std::rc::Rc;

use crate::generated::{Align, Edges, Face, Flow, Overflow, Style, Transform, Transition};
use crate::heroes::HEROES;
use crate::theme::{self, PipShape, Role};
use crate::ui::{
    button, component, label, panel, px, slot_of, ui, Children, Element, Press, SlotOf, FILL, FIT,
};
use crate::Player;

/// arriving returns style set to ease in from slightly smaller, from the
/// members of from, and to fade out as it goes, over a quarter second, with
/// the styles it enters from and leaves to. A transition the style already
/// holds stays.
fn arriving(style: Style, from: Style) -> (Style, Style, Style) {
    let motion = Transition {
        seconds: 0.25,
        ..Transition::default()
    };
    let style = Style {
        transition: Some(motion),
        ..Style::default()
    }
    .merge(style);
    let gone = Style {
        opacity: Some(0.0),
        ..Style::default()
    };
    (style, gone.clone().merge(from), gone)
}

/// column returns the style of a panel that centers its children from top
/// down, top pixels from its parent's top.
fn column(top: f32) -> Style {
    Style {
        flow: Flow::Down,
        horizontal_align: Align::Center,
        margin: Some(Edges {
            top,
            ..Edges::default()
        }),
        ..Style::default()
    }
}

/// text is one label in a type role, over the soft shadow unless plated.
#[component]
pub fn text(
    /// role is the label's step of the type scale; Body unless set.
    role: Role,
    /// text is what the label reads.
    text: String,
    /// tone colors the text; a Label role is muted and the rest are text.
    tone: Option<u32>,
    /// plated marks text on a plate or pill, which takes no shadow: on the
    /// dark plate a shadow only smears the glyphs.
    plated: bool,
    /// align places the label across; the center unless set.
    align: Option<Align>,
    /// style is drawn over the role's style.
    style: Style,
) -> Element {
    // The role's type sets the face, size and case; a label reads muted.
    let kind = role.kind();
    let fallback = if role == Role::Label {
        theme::MUTED
    } else {
        theme::TEXT
    };
    let own = Style {
        face: kind.face,
        font_size: kind.size,
        uppercase: kind.uppercase,
        shadow: !plated,
        color: tone.unwrap_or(fallback),
        horizontal_align: align.unwrap_or(Align::Center),
        text_align: Align::Center,
        ..Style::default()
    };
    ui! { <label text={text} style={own.merge(style)} /> }
}

/// plate is the dark plate under HUD text, readable over a bright sky.
#[component]
pub fn plate(
    /// flow places the children; down unless set.
    flow: Option<Flow>,
    /// style is drawn over the plate's style.
    style: Style,
    children: Vec<Element>,
) -> Element {
    let own = Style {
        flow: flow.unwrap_or(Flow::Down),
        horizontal_align: Align::Center,
        background: theme::PLATE_COLOR,
        border_radius: theme::PLATE_RADIUS,
        padding: Some(theme::PLATE_PADDING.into()),
        ..Style::default()
    };
    ui! { <panel style={own.merge(style)}>{children}</panel> }
}

/// pill is the plate rounded into a capsule with a faint parchment edge,
/// flowing right: the counter under a top strip's heading.
#[component]
pub fn pill(
    /// flow places the children; right unless set.
    flow: Option<Flow>,
    /// style is drawn over the pill's style.
    style: Style,
    children: Vec<Element>,
) -> Element {
    let own = Style {
        flow: flow.unwrap_or(Flow::Right),
        horizontal_align: Align::Center,
        background: theme::PLATE_COLOR,
        border_radius: 50.0,
        border_width: 2.0,
        border_color: theme::PILL_EDGE,
        padding: Some([3, 6].into()),
        ..Style::default()
    };
    ui! { <panel style={own.merge(style)}>{children}</panel> }
}

/// tag names a status or a result in small heading capitals, in a 1px border
/// of its tone.
#[component]
pub fn tag(
    /// text is what the tag reads.
    text: String,
    /// tone colors the border, and the text or the fill; text unless set.
    tone: Option<u32>,
    /// filled fills the tag, for a result; unset, it is outlined, for a
    /// status read in a list.
    filled: bool,
    /// style is drawn over the tag's style.
    style: Style,
) -> Element {
    let tone = tone.unwrap_or(theme::TEXT);
    let (color, background) = match filled {
        true => (theme::ON_ACCENT, tone),
        false => (tone, theme::CLEAR),
    };
    let own = Style {
        face: Face::Block,
        font_size: 12.0,
        letter_spacing: 1.0,
        uppercase: true,
        color,
        background,
        border_width: 1.0,
        border_color: tone,
        border_radius: theme::RADIUS,
        padding: Some([4, 8].into()),
        vertical_align: Align::Center,
        ..Style::default()
    };
    ui! { <label text={text} style={own.merge(style)} /> }
}

/// banner announces a moment: a centered title in the heading face with a
/// muted detail under it. It grows in as it appears and fades as it goes.
#[component]
pub fn banner(
    /// title is the banner's heading.
    title: String,
    /// detail is the line under the title, if any.
    detail: String,
    /// tone colors the title.
    tone: Option<u32>,
    /// style is drawn over the banner's style.
    style: Style,
) -> Element {
    // The title, and the detail when there is one, keep their places.
    let under = (!detail.is_empty())
        .then(|| ui! { <text role={Role::Caption} text={detail} tone={theme::MUTED} /> });
    let smaller = Transform {
        scale_x: Some(0.92),
        scale_y: Some(0.92),
        ..Transform::default()
    };
    let from = Style {
        transform: Some(smaller),
        ..Style::default()
    };
    let (own, enter, exit) = arriving(column(20.0).merge(style), from);
    ui! {
        <panel style={own} enter={enter} exit={exit}>
            <text role={Role::Title} text={title} tone={tone.unwrap_or(theme::TEXT)} />
            {under}
        </panel>
    }
}

/// score is a counter's points, each side in its tone, in the title face. It
/// sits in a pill, so its text is plated.
#[component]
pub fn score(
    /// near is the near side's points.
    near: i64,
    /// far is the far side's points.
    far: i64,
    /// near_tone colors the near side; the accent unless set.
    near_tone: Option<u32>,
    /// far_tone colors the far side; text unless set.
    far_tone: Option<u32>,
) -> Element {
    // Each side's points, and the colon between them, leave their place
    // across to the row.
    let side = |points: i64, tone: u32| {
        ui! {
            <text
                role={Role::Title}
                text={points.to_string()}
                tone={tone}
                plated
                align={Align::Start}
                style={{ margin: [0, 10] }}
            />
        }
    };
    ui! {
        <panel style={{ flow: Flow::Right, vertical_align: Align::Center }}>
            {side(near, near_tone.unwrap_or(theme::ACCENT))}
            <text role={Role::Title} text=":" tone={theme::MUTED} plated align={Align::Start} />
            {side(far, far_tone.unwrap_or(theme::TEXT))}
        </panel>
    }
}

/// pips shows a count out of a fixed total as filled and empty pips, as the
/// stock round counter does.
#[component]
pub fn pips(
    /// filled is how many pips are lit.
    filled: usize,
    /// total is how many pips show.
    total: usize,
    /// tone fills the lit pips.
    tone: u32,
    /// shape is a round point, as the stock round counter, or a narrow tick;
    /// round unless set.
    shape: PipShape,
    /// mirror fills from the right, for the far side of a counter.
    mirror: bool,
    /// style is drawn over the row's style.
    style: Style,
) -> Element {
    // Each pip is lit from the left, or from the right when mirrored.
    let size = shape.size();
    let pip = |index: usize| {
        let lit = match mirror {
            true => index + filled >= total,
            false => index < filled,
        };
        let (fill, ring) = match lit {
            true => (tone, theme::FILLED_RING),
            false => (theme::EMPTY_PIP, theme::EMPTY_RING),
        };
        ui! {
            <panel
                key={format!("pip-{index}")}
                style={{
                    width: size.width,
                    height: size.height,
                    border_radius: size.radius,
                    margin: [0, 2],
                    background: fill,
                    border_width: 2,
                    border_color: ring,
                }}
            />
        }
    };
    let own = Style {
        flow: Flow::Right,
        vertical_align: Align::Center,
        ..Style::default()
    };
    ui! { <panel style={own.merge(style)}>{(0..total).map(pip)}</panel> }
}

/// meter is a bar that fills from the left toward its value, easing to each
/// new value: a charge, a capture or a timer.
#[component]
pub fn meter(
    /// value is how full the meter is, from 0 to 1.
    value: f32,
    /// tone fills the bar; the accent unless set.
    tone: Option<u32>,
    /// width is the meter's width in pixels; 160 unless set.
    width: Option<f32>,
    /// height is the meter's height in pixels; 8 unless set.
    height: Option<f32>,
    /// style is drawn over the meter's style.
    style: Style,
) -> Element {
    // The fill scales rather than resizes, so it eases without layout work.
    let (width, height) = (width.unwrap_or(160.0), height.unwrap_or(8.0));
    let grown = Transform {
        scale_x: Some(value.clamp(0.0, 1.0)),
        scale_y: Some(1.0),
        origin_x: Some(0.0),
        origin_y: Some(50.0),
        ..Transform::default()
    };
    let fill = Style {
        width: Some(crate::ui::percent(100)),
        height: Some(crate::ui::percent(100)),
        background: tone.unwrap_or(theme::ACCENT),
        transform: Some(grown),
        transition: Some(Transition {
            seconds: theme::METER_SECONDS,
            ..Transition::default()
        }),
        ..Style::default()
    };
    let own = Style {
        width: Some(crate::ui::px(width)),
        height: Some(crate::ui::px(height)),
        background: theme::RAISED,
        border_radius: height / 2.0,
        overflow_x: Overflow::Clip,
        overflow_y: Overflow::Clip,
        ..Style::default()
    };
    ui! {
        <panel style={own.merge(style)}>
            <panel style={fill} />
        </panel>
    }
}

/// action is a button in the game's menu look: capitals on a fill that
/// lights as the pointer enters, with the main menu's hover and press sounds.
#[component]
pub fn action(
    /// text is what the action reads.
    text: String,
    /// primary marks the one action a screen leads with.
    primary: bool,
    /// quiet marks an action that should not draw the eye.
    quiet: bool,
    /// danger marks an action that ends or leaves something.
    danger: bool,
    /// disabled dims the action, which then takes no presses.
    disabled: bool,
    /// on_press runs with the player who pressed the action, as a button's
    /// does.
    on_press: Option<Press>,
    /// style is drawn over the action's style.
    style: Style,
) -> Element {
    // Each kind has its fill, edge and text, idle and hovered.
    let fill = |background| Style {
        background,
        ..Style::default()
    };
    let (idle, hover, color) = match (primary, quiet, danger) {
        (true, _, _) => (fill(theme::TEXT), fill(theme::WHITE), theme::INK),
        (false, true, _) => (fill(theme::CLEAR), fill(theme::RAISED), theme::QUIET),
        (false, false, true) => (
            Style {
                border_width: 1.0,
                border_color: theme::DANGER_EDGE,
                ..fill(theme::RAISED)
            },
            Style {
                border_color: theme::DANGER,
                ..fill(theme::DANGER_WASH)
            },
            theme::DANGER,
        ),
        (false, false, false) => (
            Style {
                border_width: 1.0,
                border_color: theme::FAINT,
                ..fill(theme::RAISED)
            },
            Style {
                border_color: theme::TEXT,
                ..fill(theme::LIT)
            },
            theme::TEXT,
        ),
    };

    // A disabled action dims, and neither lights nor ticks under the pointer.
    let mut own = Style {
        height: Some(crate::ui::px(theme::CONTROL)),
        padding: Some([0, 14].into()),
        border_radius: theme::RADIUS,
        transition: Some(Transition {
            seconds: theme::HOVER_SECONDS,
            ..Transition::default()
        }),
        ..Style::default()
    }
    .merge(idle);
    let mut held = button().sound(theme::PRESS_SOUND).disabled(disabled);
    if let Some(handler) = on_press {
        held = held.on_press(handler);
    }
    if disabled {
        own.opacity = Some(0.4);
    } else {
        held = held.hover(hover).hover_sound(theme::HOVER_SOUND);
    }
    let reads = ui! {
        <label
            text={text}
            style={{
                face: Face::Block,
                font_size: 16,
                uppercase: true,
                letter_spacing: 1,
                color: color,
                horizontal_align: Align::Center,
                vertical_align: Align::Center,
                no_wrap: true,
            }}
        />
    };
    held.style(own.merge(style)).child(reads).into()
}

/// Select runs a tab or chip selection handler on the mod with the chosen
/// index.
type Select = Rc<dyn Fn(&mut dyn Any, Player, usize)>;

/// Step runs a stepper handler on the mod with -1 or 1.
type Step = Rc<dyn Fn(&mut dyn Any, Player, i32)>;

/// Toggled runs a switch handler on the mod with the next boolean state.
type Toggled = Rc<dyn Fn(&mut dyn Any, Player, bool)>;

/// control is the button every choice control draws: the kit's hover and
/// press sounds, and a transition to its hover look. Its box stays the same
/// size in every state, so neighbors never move under the pointer.
fn control(
    style: Style,
    hover: Option<Style>,
    on_press: Option<Press>,
    children: impl Children,
) -> Element {
    let own = Style {
        transition: Some(Transition {
            seconds: theme::HOVER_SECONDS,
            ..Transition::default()
        }),
        ..Style::default()
    }
    .merge(style);
    let mut held = button()
        .style(own)
        .hover_sound(theme::HOVER_SOUND)
        .sound(theme::PRESS_SOUND);
    if let Some(hover) = hover {
        held = held.hover(hover);
    }
    if let Some(on_press) = on_press {
        held = held.on_press(on_press);
    }
    held.child(children).into()
}

/// control_text is a choice control's centered one-line text.
fn control_text(text: impl Into<String>, color: u32, block: bool) -> Element {
    label()
        .text(text)
        .style(Style {
            face: if block { Face::Block } else { Face::Body },
            font_size: if block { 15.0 } else { 16.0 },
            uppercase: block,
            letter_spacing: if block { 1.0 } else { 0.0 },
            color,
            horizontal_align: Align::Center,
            vertical_align: Align::Center,
            no_wrap: true,
            ..Style::default()
        })
        .into()
}

/// keyed attaches key to element when key is non-empty.
fn keyed(element: Element, key: String) -> Element {
    if key.is_empty() {
        element
    } else {
        element.key(key)
    }
}

/// tabs is a row of equal tabs across its width, each a name over a rule:
/// the selected tab's name lit over an accent rule, the rest quiet over a
/// hairline.
pub fn tabs() -> Tabs {
    Tabs::default()
}

/// Tabs configures a [`tabs`] control.
#[derive(Clone, Default)]
pub struct Tabs {
    key: String,
    tabs: Vec<String>,
    selected: usize,
    on_select: Option<Select>,
    style: Style,
}

impl Tabs {
    /// key keeps the control's node in a list while the list changes.
    pub fn key(mut self, key: impl ToString) -> Self {
        self.key = key.to_string();
        self
    }

    /// tabs sets the pages' names, in order.
    pub fn tabs<T: Into<String>>(mut self, tabs: impl IntoIterator<Item = T>) -> Self {
        self.tabs = tabs.into_iter().map(Into::into).collect();
        self
    }

    /// selected is the index of the page the screen shows.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// on_select runs handler on the mod with the player and the index of
    /// the tab they pressed.
    pub fn on_select<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, usize) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |m, player, index| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, index);
            }
        }));
        self
    }

    /// style is drawn over the tabs row's style.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl From<Tabs> for Element {
    fn from(component: Tabs) -> Self {
        let Tabs {
            key,
            tabs,
            selected,
            on_select,
            style,
        } = component;
        let items: Vec<Element> = tabs
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let on = index == selected;
                let hover = (!on).then(|| Style {
                    background: theme::RAISED,
                    ..Style::default()
                });
                let press = on_select.as_ref().map(|run| {
                    let run = run.clone();
                    Press::from_erased(move |m, player| run(m, player, index))
                });
                let heading = panel()
                    .style(Style {
                        width: Some(FILL),
                        height: Some(px(theme::CONTROL + 5.0)),
                        ..Style::default()
                    })
                    .child(control_text(
                        name,
                        if on { theme::TEXT } else { theme::QUIET },
                        true,
                    ));
                let rule = panel().style(Style {
                    width: Some(FILL),
                    height: Some(px(3.0)),
                    background: if on { theme::ACCENT } else { theme::HAIRLINE },
                    ..Style::default()
                });
                control(
                    Style {
                        flow: Flow::Down,
                        width: Some(FILL),
                        height: Some(px(theme::CONTROL + 8.0)),
                        ..Style::default()
                    },
                    hover,
                    press,
                    vec![Element::from(heading), Element::from(rule)],
                )
            })
            .collect();
        let own = Style {
            flow: Flow::Right,
            width: Some(FILL),
            ..Style::default()
        }
        .merge(style);
        keyed(panel().style(own).child(items).into(), key)
    }
}

impl Children for Tabs {
    fn slot(self) -> SlotOf {
        slot_of(self.into())
    }
}

/// chips is a row of outlined options whose chosen one fills with the accent
/// at 35% under an accent edge, and the rest light as the pointer enters.
pub fn chips() -> Chips {
    Chips::default()
}

/// Chips configures a [`chips`] control.
#[derive(Clone, Default)]
pub struct Chips {
    key: String,
    options: Vec<String>,
    selected: Option<usize>,
    on_select: Option<Select>,
    style: Style,
}

impl Chips {
    /// key keeps the control's node in a list while the list changes.
    pub fn key(mut self, key: impl ToString) -> Self {
        self.key = key.to_string();
        self
    }

    /// options sets the option names, in order.
    pub fn options<T: Into<String>>(mut self, options: impl IntoIterator<Item = T>) -> Self {
        self.options = options.into_iter().map(Into::into).collect();
        self
    }

    /// selected is the index of the chosen option, or None for no selection.
    pub fn selected(mut self, index: impl Into<Option<usize>>) -> Self {
        self.selected = index.into();
        self
    }

    /// on_select runs handler on the mod with the player and the index of
    /// the chip they pressed.
    pub fn on_select<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, usize) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |m, player, index| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, index);
            }
        }));
        self
    }

    /// style is drawn over the chips row's style.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl From<Chips> for Element {
    fn from(component: Chips) -> Self {
        let Chips {
            key,
            options,
            selected,
            on_select,
            style,
        } = component;
        let len = options.len();
        let items: Vec<Element> = options
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let on = selected == Some(index);
                let hover = (!on).then(|| Style {
                    background: theme::RAISED,
                    border_color: theme::FAINT,
                    ..Style::default()
                });
                let press = on_select.as_ref().map(|run| {
                    let run = run.clone();
                    Press::from_erased(move |m, player| run(m, player, index))
                });
                let right = if index + 1 == len { 0.0 } else { 8.0 };
                control(
                    Style {
                        height: Some(px(theme::CONTROL)),
                        padding: Some([0, 12].into()),
                        margin: Some([0.0, right, 0.0, 0.0].into()),
                        border_radius: theme::RADIUS,
                        border_width: 1.0,
                        border_color: if on { theme::ACCENT } else { theme::HAIRLINE },
                        background: if on { theme::CHOSEN } else { theme::CLEAR },
                        ..Style::default()
                    },
                    hover,
                    press,
                    control_text(name, theme::TEXT, false),
                )
            })
            .collect();
        let own = Style {
            flow: Flow::Right,
            ..Style::default()
        }
        .merge(style);
        keyed(panel().style(own).child(items).into(), key)
    }
}

impl Children for Chips {
    fn slot(self) -> SlotOf {
        slot_of(self.into())
    }
}

/// stepper is a value between two arrows, each a full control square, so a
/// player steps through a list without a menu. It fills its width unless its
/// style says otherwise.
pub fn stepper() -> Stepper {
    Stepper::default()
}

/// Stepper configures a [`stepper`] control.
#[derive(Clone, Default)]
pub struct Stepper {
    key: String,
    value: String,
    on_step: Option<Step>,
    style: Style,
}

impl Stepper {
    /// key keeps the control's node in a list while the list changes.
    pub fn key(mut self, key: impl ToString) -> Self {
        self.key = key.to_string();
        self
    }

    /// value is the current value's name.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// on_step runs handler on the mod with -1 for the left arrow and 1 for
    /// the right.
    pub fn on_step<M: 'static>(mut self, handler: impl Fn(&mut M, Player, i32) + 'static) -> Self {
        self.on_step = Some(Rc::new(move |m, player, step| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, step);
            }
        }));
        self
    }

    /// style is drawn over the stepper's style.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl From<Stepper> for Element {
    fn from(component: Stepper) -> Self {
        let Stepper {
            key,
            value,
            on_step,
            style,
        } = component;
        let arrow = |glyph: &str, step: i32| {
            let press = on_step.as_ref().map(|run| {
                let run = run.clone();
                Press::from_erased(move |m, player| run(m, player, step))
            });
            control(
                Style {
                    width: Some(px(theme::CONTROL)),
                    height: Some(px(theme::CONTROL)),
                    background: theme::RAISED,
                    border_radius: theme::RADIUS,
                    ..Style::default()
                },
                Some(Style {
                    background: theme::LIT,
                    ..Style::default()
                }),
                press,
                label().text(glyph).style(Style {
                    font_size: 30.0,
                    bold: true,
                    color: theme::TEXT,
                    horizontal_align: Align::Center,
                    vertical_align: Align::Center,
                    margin: Some([0, 0, 3, 0].into()),
                    ..Style::default()
                }),
            )
        };
        let center: Element = panel()
            .style(Style {
                width: Some(FILL),
                height: Some(px(theme::CONTROL)),
                margin: Some([0, 4].into()),
                background: theme::PLATE,
                border_radius: theme::RADIUS,
                border_width: 1.0,
                border_color: theme::HAIRLINE,
                ..Style::default()
            })
            .child(control_text(value, theme::TEXT, false))
            .into();
        let own = Style {
            flow: Flow::Right,
            width: Some(FILL),
            ..Style::default()
        }
        .merge(style);
        keyed(
            panel()
                .style(own)
                .child(vec![arrow("‹", -1), center, arrow("›", 1)])
                .into(),
            key,
        )
    }
}

impl Children for Stepper {
    fn slot(self) -> SlotOf {
        slot_of(self.into())
    }
}

/// switch is a track whose knob sits right on an accent fill when on and
/// left on a lit fill when off, beside the setting's name.
pub fn switch() -> Switch {
    Switch::default()
}

/// Switch configures a [`switch`] control.
#[derive(Clone, Default)]
pub struct Switch {
    key: String,
    on: bool,
    text: String,
    children: Vec<Element>,
    on_toggle: Option<Toggled>,
    style: Style,
}

impl Switch {
    /// key keeps the control's node in a list while the list changes.
    pub fn key(mut self, key: impl ToString) -> Self {
        self.key = key.to_string();
        self
    }

    /// on is whether the switch is turned on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// text names the setting beside the switch.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// child adds label content beside the switch.
    pub fn child(mut self, children: impl Children) -> Self {
        self.children.extend(crate::ui::elements(children));
        self
    }

    /// on_toggle runs handler on the mod with the player and the state a
    /// press asks for (`!on`).
    pub fn on_toggle<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, bool) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(move |m, player, next| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, next);
            }
        }));
        self
    }

    /// style is drawn over the switch's style.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl From<Switch> for Element {
    fn from(component: Switch) -> Self {
        let Switch {
            key,
            on,
            text,
            mut children,
            on_toggle,
            style,
        } = component;
        let press = on_toggle.map(|run| {
            let next = !on;
            Press::from_erased(move |m, player| run(m, player, next))
        });
        let knob = panel().style(Style {
            width: Some(px(14.0)),
            height: Some(px(14.0)),
            margin: Some(3.into()),
            border_radius: 7.0,
            horizontal_align: if on { Align::End } else { Align::Start },
            background: if on { theme::ON_ACCENT } else { theme::QUIET },
            ..Style::default()
        });
        let track: Element = panel()
            .style(Style {
                width: Some(px(36.0)),
                height: Some(px(20.0)),
                vertical_align: Align::Center,
                border_radius: 10.0,
                background: if on { theme::ACCENT } else { theme::LIT },
                transition: Some(Transition {
                    seconds: theme::HOVER_SECONDS,
                    ..Transition::default()
                }),
                ..Style::default()
            })
            .child(knob)
            .into();
        let label_color = if on { theme::TEXT } else { theme::QUIET };
        let label_style = Style {
            font_size: 16.0,
            color: label_color,
            ..Style::default()
        };
        let caption = if !children.is_empty() {
            if children.len() == 1
                && children[0].node.kind == crate::generated::Kind::Label
                && children[0].node.style == Style::default()
            {
                children[0].node.style = label_style;
            }
            Some(
                panel()
                    .style(Style {
                        vertical_align: Align::Center,
                        margin: Some([0, 0, 0, 8].into()),
                        ..Style::default()
                    })
                    .child(children)
                    .into(),
            )
        } else if !text.is_empty() {
            Some(
                panel()
                    .style(Style {
                        vertical_align: Align::Center,
                        margin: Some([0, 0, 0, 8].into()),
                        ..Style::default()
                    })
                    .child(label().text(text).style(label_style))
                    .into(),
            )
        } else {
            None
        };
        let mut parts = vec![track];
        if let Some(caption) = caption {
            parts.push(caption);
        }
        let own = Style {
            flow: Flow::Right,
            height: Some(px(theme::ROW_CONTROL)),
            ..Style::default()
        }
        .merge(style);
        keyed(control(own, None, press, parts), key)
    }
}

impl Children for Switch {
    fn slot(self) -> SlotOf {
        slot_of(self.into())
    }
}

/// top_strip is the top block of an arena HUD: a heading in spaced capitals,
/// the counter pill, and a line under it. Under the kept team bar, the
/// heading and pill fit above the stock objective bar and the line goes below
/// that bar. Its children are the counter's content, such as a score and
/// pips.
#[component]
pub fn top_strip(
    /// heading names the mode or round and the lane, over the counter.
    heading: String,
    /// line is a short line under the counter, such as a clock or the news.
    line: String,
    /// line_tone colors the line; text unless set.
    line_tone: Option<u32>,
    /// keep_team_bar seats the strip under the stock team bar, which keeps
    /// its clock, heroes and player slots; unset, it takes the bar's place.
    keep_team_bar: bool,
    children: Vec<Element>,
) -> Element {
    // The heading sits over the counter pill, and the line reads under both.
    let over = (!heading.is_empty()).then(|| {
        ui! { <text role={Role::Label} text={heading} style={{ letter_spacing: 1 }} /> }
    });
    let under = (!line.is_empty()).then(|| {
        ui! {
            <text
                role={Role::Label}
                text={line}
                tone={line_tone.unwrap_or(theme::TEXT)}
                style={{ margin: [4, 0, 0, 0], font_size: 18, letter_spacing: 1 }}
            />
        }
    });
    let counter = ui! { <pill style={{ margin: [4, 0, 0, 0] }}>{children}</pill> };

    // In the bar's place, one column holds them all; under the kept bar, the
    // line has its own below the objective bar.
    if !keep_team_bar {
        return ui! { <panel style={column(14.0)}>{over}{counter}{under}</panel> };
    }
    let below =
        under.map(|line| ui! { <panel style={column(theme::OBJECTIVE_BAR_BOTTOM)}>{line}</panel> });
    ui! {
        <panel style={{ width: FILL, height: FILL }}>
            <panel style={column(theme::TEAM_BAR_BOTTOM)}>{over}{counter}</panel>
            {below}
        </panel>
    }
}

/// ROSTER_ROWS is the most players the roster shows, above the minimap.
pub const ROSTER_ROWS: usize = 6;

/// ROSTER_NAME is the most characters a roster name shows.
const ROSTER_NAME: usize = 24;

/// PORTRAIT is the portrait square's side, its 1px edge included, BADGE the
/// side of the avatar badge on a portrait's corner, ROSTER_PITCH the distance
/// from one row's top to the next, and ROSTER_MENU_GAP the space between a
/// row's menu and the roster.
const PORTRAIT: f32 = 44.0;
const BADGE: f32 = 18.0;
const ROSTER_PITCH: f32 = PORTRAIT + 8.0;
const ROSTER_MENU_GAP: f32 = 8.0;

/// row is one player as the roster shows them: name and activity, then the
/// portrait, whose edge reads in the accent on the viewing player's own row.
#[component]
pub fn row(
    /// name is the player's name.
    name: String,
    /// own marks the viewing player's own row.
    own: bool,
    /// hero is the player's hero as the pawn reports it, or 0 without one.
    hero: u32,
    /// activity is the line under the name, such as Free roam.
    activity: String,
    /// steam_id badges the portrait's corner with the player's Steam avatar;
    /// 0 shows none.
    steam_id: u64,
    /// selected edges the portrait in the accent, as for the row a menu
    /// shows.
    selected: bool,
    /// on_press makes the row a button the viewer presses while they have a
    /// cursor, such as to open a card about that player.
    on_press: Option<Press>,
    /// menu draws beside the row: left of the roster, its top level with the
    /// row's, such as the menu a press of the row opens. One menu shows at a
    /// time, the first row's that has one, and only while that row has room.
    /// roster_key leaves the menu out, so a caller keys its contents itself.
    menu: Option<Element>,
) -> Element {
    // The name and its line align right, against the portrait.
    let right = Style {
        horizontal_align: Align::End,
        text_align: Align::End,
        ..Style::default()
    };
    let under = Style {
        margin: Some(Edges {
            top: 1.0,
            ..Edges::default()
        }),
        ..right.clone()
    };
    let words = ui! {
        <panel style={{ flow: Flow::Down, vertical_align: Align::Center, margin: [0, 12, 0, 0] }}>
            <text role={Role::Label} text={clip(&name.to_uppercase(), ROSTER_NAME)} tone={theme::TEXT} style={right} />
            <text role={Role::Caption} text={activity} tone={theme::MUTED} style={under} />
        </panel>
    };

    // The portrait sits in a 1px edge on a raised square, empty without a
    // hero, with the player's avatar on its lower left corner.
    let picture = HEROES.iter().find(|known| known.id == hero).map(|known| {
        ui! { <image src={known.portrait} style={{ width: crate::ui::percent(100), height: crate::ui::percent(100) }} /> }
    });
    let badge = (steam_id != 0).then(|| {
        ui! {
            <avatar
                steam_id={steam_id}
                style={{
                    width: BADGE,
                    height: BADGE,
                    horizontal_align: Align::Start,
                    vertical_align: Align::End,
                    border_radius: BADGE / 2.0,
                    border_width: 1,
                    border_color: theme::DIM,
                }}
            />
        }
    });
    let edge = if own || selected {
        theme::ACCENT
    } else {
        theme::DIM
    };
    let portrait = ui! {
        <panel style={{ width: PORTRAIT, height: PORTRAIT, padding: 1, vertical_align: Align::Center, background: edge }}>
            <panel style={{ width: crate::ui::percent(100), height: crate::ui::percent(100), background: theme::RAISED }}>
                {picture}
                {badge}
            </panel>
        </panel>
    };

    // A player who joins slides in from the edge. A pressable row is a button
    // whose ground lifts under the pointer.
    let lying = Style {
        flow: Flow::Right,
        horizontal_align: Align::End,
        margin: Some(Edges {
            bottom: 8.0,
            ..Edges::default()
        }),
        ..Style::default()
    };
    let slid = Transform {
        translate_x: 16.0,
        ..Transform::default()
    };
    let from = Style {
        transform: Some(slid),
        ..Style::default()
    };
    let mut shown: Element = match on_press {
        None => {
            let (style, enter, exit) = arriving(lying, from);
            ui! { <panel style={style} enter={enter} exit={exit}>{words}{portrait}</panel> }
        }
        Some(handler) => {
            let lifting = Style {
                border_radius: theme::RADIUS,
                transition: Some(Transition {
                    seconds: theme::HOVER_SECONDS,
                    ..Transition::default()
                }),
                ..lying
            };
            let (style, enter, exit) = arriving(lifting, from);
            ui! {
                <button
                    style={style}
                    hover={{ background: theme::RAISED }}
                    enter={enter}
                    exit={exit}
                    hover_sound={theme::HOVER_SOUND}
                    sound={theme::PRESS_SOUND}
                    on_press={handler}
                >
                    {words}
                    {portrait}
                </button>
            }
        }
    };
    shown.roster_menu = menu.map(Box::new);
    shown
}

/// roster stacks up to ROSTER_ROWS players down the top right corner, each
/// one's hero portrait at the edge with their name and a line, such as what
/// they are doing or their score, to its left. Its children are its rows,
/// and without one it draws nothing. A mode that hides the stock scoreboard's
/// heroes shows who else is here with it.
#[component]
pub fn roster(
    /// top is the roster's top margin in pixels; under the FPS readout unless
    /// set.
    top: Option<f32>,
    children: Vec<Element>,
) -> Option<Element> {
    // Without a row there is nothing to draw.
    if children.is_empty() {
        return None;
    }

    // The rows stack down the right edge, and a row's menu hangs to their
    // left, level with its row. The column keeps its place whether a menu
    // shows, so opening one keeps every row's panels.
    let mut menu = None;
    let mut rows = Vec::with_capacity(children.len().min(ROSTER_ROWS));
    for (index, mut row) in children.into_iter().take(ROSTER_ROWS).enumerate() {
        let held = row.roster_menu.take();
        if menu.is_none() {
            if let Some(held) = held {
                menu = Some((index as f32 * ROSTER_PITCH, *held));
            }
        }
        rows.push(row.key(format!("row-{index}")));
    }
    let hang = menu.map(|(offset, menu)| {
        panel()
            .key("menu")
            .style(Style {
                margin: Some([offset, ROSTER_MENU_GAP, 0.0, 0.0].into()),
                ..Style::default()
            })
            .child(menu)
    });
    let column = panel()
        .key("column")
        .style(Style {
            flow: Flow::Down,
            horizontal_align: Align::End,
            ..Style::default()
        })
        .child(rows);
    let own = Style {
        width: Some(FIT),
        height: Some(FIT),
        flow: Flow::Right,
        horizontal_align: Align::End,
        vertical_align: Align::Start,
        margin: Some(Edges {
            top: top.unwrap_or(theme::FPS_READOUT_BOTTOM),
            right: 24.0,
            ..Edges::default()
        }),
        ..Style::default()
    };
    Some(panel().style(own).child(hang).child(column).into())
}

/// roster_key returns what the roster of rows shows, to redraw only when it
/// changes.
pub fn roster_key(rows: &[Row]) -> String {
    // Each row the roster shows is a line: its marks, name, hero, activity
    // and account.
    let line = |row: &Row| {
        let mut line = String::new();
        for (set, mark) in [
            (row.own, '*'),
            (row.selected, '+'),
            (row.on_press.is_some(), '>'),
        ] {
            if set {
                line.push(mark);
            }
        }
        line.push_str(&format!("{}\t{}\t{}\t", row.name, row.hero, row.activity));
        if row.steam_id != 0 {
            line.push_str(&row.steam_id.to_string());
        }
        line
    };
    let lines: Vec<String> = rows.iter().take(ROSTER_ROWS).map(line).collect();
    lines.join("\n")
}

/// clip shortens text to at most width characters, at a word boundary when
/// the cut leaves one, and marks the cut with an ellipsis.
fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let cut: String = text.chars().take(width - 1).collect();
    let cut = match cut.rfind(' ') {
        Some(space) if space > 0 => &cut[..space],
        _ => cut.as_str(),
    };
    format!("{}…", cut.trim_end_matches([' ', '\t', '\n']))
}
