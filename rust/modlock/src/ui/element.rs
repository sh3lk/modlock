//! element holds the elements a mod builds its interface from: one Tag for
//! each kind of panel the game draws, made by a function named for it.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::generated::{
    ActionPhase, Binding, BindingVariablesEntry, Clock, Cycle, DocumentFailure, DocumentInput,
    Dropdown, HeroLook, Kind, Menu, MenuMode, Node, NodeInput, NodeVariablesEntry, Range,
    RangeHandle, Row, RowFieldsEntry, Scaling, Slider, Style, TextEntry, Toggle, Wheel,
};
use crate::items::item_id;
use crate::Player;

/// Run runs a handler on the mod with the player and what the event tells of.
type Run<Told> = Rc<dyn Fn(&mut dyn Any, Player, Told)>;

/// Typed runs an entry's or list's handler on the mod with the player and
/// text.
type Typed = Rc<dyn Fn(&mut dyn Any, Player, &str)>;

/// Turned runs a slider's handler on the mod with the player and a step of
/// their wheel.
type Turned = Rc<dyn Fn(&mut dyn Any, Player, &Wheel)>;

/// RangeValues runs a range's move or release handler on the mod with the
/// player and all handle values in order.
type RangeValues = Rc<dyn Fn(&mut dyn Any, Player, &[f32])>;

/// RangeHold runs a range's hold-phase handler on the mod with the player,
/// the held handle's name and its phase.
type RangeHold = Rc<dyn Fn(&mut dyn Any, Player, &str, ActionPhase)>;

/// Action runs a layout's handler on the mod with the player, the action and
/// its payload.
type Action = Rc<dyn Fn(&mut dyn Any, Player, &str, &str)>;

/// DocumentFailed runs a document input's failure handler on the mod with the
/// player and why the submission ended.
type DocumentFailed = Rc<dyn Fn(&mut dyn Any, Player, DocumentFailure)>;

/// Pressing runs a press's handler on the mod with the player who pressed.
type Pressing = dyn Fn(&mut dyn Any, Player);

/// Press is the handler of a press, as a button's on_press takes it. A
/// component takes one as a property of type Option<Press>, and hands it to
/// the button it draws.
#[derive(Clone)]
pub struct Press(Rc<Pressing>);

impl Press {
    /// from_erased builds a Press from a type-erased closure.
    pub(crate) fn from_erased(handler: impl Fn(&mut dyn Any, Player) + 'static) -> Self {
        Self(Rc::new(handler))
    }

    /// run runs the handler on the mod with the player who pressed.
    pub(crate) fn run(&self, m: &mut dyn Any, player: Player) {
        (self.0)(m, player)
    }
}

/// Pressed is what on_press takes: a method of the mod M, such as
/// Self::ready, a closure that takes the mod and the player, or a Press a
/// component was given.
pub trait Pressed<M> {
    /// press returns the handler as an element keeps it.
    fn press(self) -> Press;
}

impl<M: 'static, F: Fn(&mut M, Player) + 'static> Pressed<M> for F {
    fn press(self) -> Press {
        Press(Rc::new(move |m, player| {
            if let Some(m) = m.downcast_mut::<M>() {
                self(m, player);
            }
        }))
    }
}

impl Pressed<Press> for Press {
    fn press(self) -> Press {
        self
    }
}

/// Handlers are the handlers of one button, input, list or layout; each is
/// None when unset. Each runs on the mod.
#[derive(Clone, Default)]
pub(crate) struct Handlers {
    /// press runs when the player presses a button.
    pub press: Option<Press>,
    /// action runs when a layout's script sends a press, with its action and
    /// its payload as JSON text.
    pub action: Option<Action>,
    /// bound maps each bound layout panel id to its press handler.
    pub bound: HashMap<String, Press>,
    /// text runs when the player types in an entry.
    pub text: Option<Typed>,
    /// number runs when the player drags a slider.
    pub number: Option<Run<f32>>,
    /// on runs when the player checks a toggle.
    pub on: Option<Run<bool>>,
    /// choice runs when the player picks an option.
    pub choice: Option<Run<usize>>,
    /// wheel runs when the player turns the wheel over a slider.
    pub wheel: Option<Turned>,
    /// range_change runs when the player releases a range handle.
    pub range_change: Option<RangeValues>,
    /// range_move runs while the player drags a range handle.
    pub range_move: Option<RangeValues>,
    /// range_hold runs when the player takes, releases or cancels a range
    /// handle.
    pub range_hold: Option<RangeHold>,
    /// row runs when the player chooses a row in a list.
    pub row: Option<Typed>,
    /// document_submit runs when a document input submits a whole document.
    pub document_submit: Option<Typed>,
    /// document_failure runs when a document input's submission ends without
    /// a document.
    pub document_failure: Option<DocumentFailed>,
}

impl Handlers {
    /// any reports whether any handler is set.
    pub fn any(&self) -> bool {
        self.press.is_some()
            || self.action.is_some()
            || !self.bound.is_empty()
            || self.text.is_some()
            || self.number.is_some()
            || self.on.is_some()
            || self.choice.is_some()
            || self.wheel.is_some()
            || self.range_change.is_some()
            || self.range_move.is_some()
            || self.range_hold.is_some()
            || self.row.is_some()
            || self.document_submit.is_some()
            || self.document_failure.is_some()
    }
}

/// PanelBinding configures one named panel inside a `<layout>` element.
/// Properties left unset keep the layout author's value; dropping a
/// previously set property restores it (except `src`, which Panorama cannot
/// read back).
#[derive(Clone, Default)]
pub struct PanelBinding {
    pub(crate) wire: Binding,
    pub(crate) on_press: Option<Press>,
}

/// binding starts an empty [`PanelBinding`] for a named panel inside a
/// `<layout>`.
pub fn binding() -> PanelBinding {
    PanelBinding::default()
}

impl PanelBinding {
    /// new starts an empty [`PanelBinding`].
    pub fn new() -> Self {
        Self::default()
    }

    /// text sets a label panel's plain text.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.wire.text = Some(text.into());
        self
    }

    /// token sets a label panel's localized token (e.g. `#Citadel_HeroName_Haze`).
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.wire.token = Some(token.into());
        self
    }

    /// variable fills a `{s:name}` placeholder in the bound token's text.
    pub fn variable(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let entry = BindingVariablesEntry {
            key: name.into(),
            value: value.into(),
        };
        self.wire.variables.retain(|held| held.key != entry.key);
        self.wire.variables.push(entry);
        self.wire.variables.sort_by(|a, b| a.key.cmp(&b.key));
        self
    }

    /// visible shows or hides the bound panel.
    pub fn visible(mut self, visible: bool) -> Self {
        self.wire.visible = Some(visible);
        self
    }

    /// class adds space-separated CSS classes to the bound panel.
    pub fn class(mut self, classes: &str) -> Self {
        self.wire.classes = classes.split_whitespace().map(str::to_owned).collect();
        self
    }

    /// style writes inline style properties over the bound panel's own style.
    pub fn style(mut self, style: Style) -> Self {
        self.wire.style = Some(style);
        self
    }

    /// src sets an image panel's content path.
    pub fn src(mut self, src: impl Into<String>) -> Self {
        self.wire.image = Some(src.into());
        self
    }

    /// on_press runs handler on the mod when the player presses the bound
    /// panel.
    pub fn on_press<M>(mut self, handler: impl Pressed<M>) -> Self {
        self.wire.press = true;
        self.on_press = Some(handler.press());
        self
    }
}

/// ListRow is one row passed to [`Rows::new`] for a virtualized `<list>`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListRow {
    /// key uniquely identifies the row within its list (1..=64 bytes).
    pub key: String,
    /// rank is the primary ascending sort key.
    pub rank: f64,
    /// sort is the secondary ascending lexicographical sort key.
    pub sort: String,
    /// fields holds the template placeholder values (`{name}`) for this row.
    pub fields: Vec<(String, String)>,
}

impl ListRow {
    /// new constructs a ListRow with key, rank 0, empty sort and no fields.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            ..Self::default()
        }
    }

    /// rank sets the primary ascending sort key.
    pub fn rank(mut self, rank: f64) -> Self {
        self.rank = rank;
        self
    }

    /// sort sets the secondary ascending sort key.
    pub fn sort(mut self, sort: impl Into<String>) -> Self {
        self.sort = sort.into();
        self
    }

    /// field sets the value of template placeholder `{name}` on this row.
    pub fn field(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        let value = value.into();
        if let Some(existing) = self.fields.iter_mut().find(|(k, _)| *k == name) {
            existing.1 = value;
        } else {
            self.fields.push((name, value));
        }
        self
    }
}

/// Rows is an immutable, pre-ordered collection of list rows held by the mod
/// and shared cheaply across draws so redrawing an unchanged list does not
/// re-sort its rows.
#[derive(Clone, Default)]
pub struct Rows(Rc<RowsInner>);

#[derive(Default)]
struct RowsInner {
    order: Vec<Row>,
    at: HashMap<String, u32>,
}

impl Rows {
    /// new orders rows by ascending rank, then sort, then key, keeping the
    /// last row when multiple rows share a key.
    pub fn new(rows: impl IntoIterator<Item = ListRow>) -> Self {
        let mut items: Vec<ListRow> = rows.into_iter().collect();

        // Fast path: check if items are already non-decreasing with distinct
        // keys so pre-sorted lists avoid sorting and hash deduplication.
        let mut ordered = true;
        let mut seen = HashSet::with_capacity(items.len());
        let mut prev: Option<(f64, &str, &str)> = None;
        for row in &items {
            if !seen.insert(row.key.as_str()) {
                ordered = false;
                break;
            }
            let cur = (row.rank, row.sort.as_str(), row.key.as_str());
            if let Some(last) = prev {
                if compare_order(last, cur).is_gt() {
                    ordered = false;
                    break;
                }
            }
            prev = Some(cur);
        }

        if !ordered {
            // Keep the last row for each key, then sort by (rank, sort, key).
            let mut last_index: HashMap<String, usize> = HashMap::with_capacity(items.len());
            for (index, row) in items.iter().enumerate() {
                last_index.insert(row.key.clone(), index);
            }
            let mut deduped: Vec<ListRow> = items
                .into_iter()
                .enumerate()
                .filter(|(index, row)| last_index.get(&row.key) == Some(index))
                .map(|(_, row)| row)
                .collect();
            deduped.sort_by(|a, b| {
                compare_order(
                    (a.rank, a.sort.as_str(), a.key.as_str()),
                    (b.rank, b.sort.as_str(), b.key.as_str()),
                )
            });
            items = deduped;
        }

        let mut order = Vec::with_capacity(items.len());
        let mut at = HashMap::with_capacity(items.len());
        for (index, row) in items.into_iter().enumerate() {
            let mut fields: Vec<RowFieldsEntry> = row
                .fields
                .into_iter()
                .map(|(key, value)| RowFieldsEntry { key, value })
                .collect();
            fields.sort_by(|a, b| a.key.cmp(&b.key));
            at.insert(row.key.clone(), index as u32);
            order.push(Row {
                key: row.key,
                fields,
            });
        }
        Self(Rc::new(RowsInner { order, at }))
    }

    /// len returns the number of distinct rows held.
    pub fn len(&self) -> usize {
        self.0.order.len()
    }

    /// is_empty reports whether the collection holds no rows.
    pub fn is_empty(&self) -> bool {
        self.0.order.is_empty()
    }

    /// index_of returns the 0-based position of key in the ordered list.
    pub(crate) fn index_of(&self, key: &str) -> Option<u32> {
        self.0.at.get(key).copied()
    }

    /// slice returns a copy of the rows in `start..end`.
    pub(crate) fn slice(&self, start: usize, end: usize) -> Vec<Row> {
        self.0.order[start..end].to_vec()
    }
}

/// compare_order orders list rows by ascending rank, then sort, then key.
fn compare_order(a: (f64, &str, &str), b: (f64, &str, &str)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0)
        .then_with(|| a.1.cmp(b.1))
        .then_with(|| a.2.cmp(b.2))
}

/// ListSpec holds a `<list>` element's template, rows and styling until
/// layout fills its wire `List` window for a specific player.
#[derive(Clone, Default)]
pub(crate) struct ListSpec {
    pub row_height: f32,
    pub template: Option<Element>,
    pub rows: Rows,
    pub selected: String,
    pub focus_style: Option<Style>,
    pub selected_style: Option<Style>,
}

/// Slot is what one child call gave an element: one element, or a list whose
/// elements keep their places within it, so a list that grows moves no
/// element after it.
#[derive(Clone)]
pub(crate) enum Slot {
    One(Box<Element>),
    Many(Vec<Element>),
}

/// Element is one drawn element with its children: what a Tag builds, a
/// component returns and show takes.
#[derive(Clone)]
pub struct Element {
    /// key keeps the element's node in a list while the list changes.
    pub(crate) key: String,
    /// node holds the element's kind and properties as the game takes them,
    /// without its id and children.
    pub(crate) node: Node,
    pub(crate) children: Vec<Slot>,
    pub(crate) handlers: Handlers,
    /// list_spec holds a `<list>` element's row template and rows until
    /// layout slices the player's window.
    pub(crate) list_spec: Option<Box<ListSpec>>,
    /// roster_menu holds the menu attached to a HUD roster row until the
    /// roster hangs it beside the column.
    pub(crate) roster_menu: Option<Box<Element>>,
}

/// Children is what an element may hold: an element, or any list of them,
/// such as a Vec, an iterator or an Option, which holds one or none.
pub trait Children {
    #[doc(hidden)]
    fn slot(self) -> SlotOf;
}

/// SlotOf is the slot a Children makes.
#[doc(hidden)]
pub struct SlotOf(pub(crate) Slot);

/// spare returns value as a node keeps a part most nodes leave unset: None
/// for a value that sets nothing, which then takes no room and is not sent.
fn spare<T: Default + PartialEq>(value: T) -> Option<Box<T>> {
    (value != T::default()).then(|| Box::new(value))
}

/// slot_of returns the slot of one element. #[component] writes it for a
/// component, which is one element where it stands.
#[doc(hidden)]
pub fn slot_of(element: Element) -> SlotOf {
    SlotOf(Slot::One(Box::new(element)))
}

/// elements returns the elements children holds, in order. #[component]
/// writes it for a component that takes children.
#[doc(hidden)]
pub fn elements(children: impl Children) -> Vec<Element> {
    match children.slot().0 {
        Slot::One(element) => vec![*element],
        Slot::Many(elements) => elements,
    }
}

impl Element {
    /// key keeps the element's node in a list while the list changes, as a
    /// tag's key does.
    pub fn key(mut self, key: impl ToString) -> Self {
        self.key = key.to_string();
        self
    }

    /// panels returns how many panels the game draws for the element: itself
    /// and every element it holds.
    pub fn panels(&self) -> usize {
        let held = |slot: &Slot| match slot {
            Slot::One(element) => element.panels(),
            Slot::Many(elements) => elements.iter().map(Element::panels).sum(),
        };
        1 + self.children.iter().map(held).sum::<usize>()
    }
}

impl Children for Element {
    fn slot(self) -> SlotOf {
        SlotOf(Slot::One(Box::new(self)))
    }
}

impl<K> Children for Tag<K> {
    fn slot(self) -> SlotOf {
        SlotOf(Slot::One(Box::new(self.element)))
    }
}

impl<I, T> Children for I
where
    I: IntoIterator<Item = T>,
    T: Into<Element>,
{
    fn slot(self) -> SlotOf {
        SlotOf(Slot::Many(self.into_iter().map(Into::into).collect()))
    }
}

/// tag names each kind of element a Tag builds.
pub mod tag {
    /// Panel groups its children.
    pub struct Panel;
    /// Label shows text.
    pub struct Label;
    /// Image shows an image from the game's content.
    pub struct Image;
    /// Button holds its children and reports each press.
    pub struct Button;
    /// Hero shows a picture of a hero.
    pub struct Hero;
    /// Avatar shows a player's Steam picture.
    pub struct Avatar;
    /// Entry is a box the player types a line into.
    pub struct Entry;
    /// Slider is a bar the player drags to a number.
    pub struct Slider;
    /// Range is a track with several named handles the player drags along it.
    pub struct Range;
    /// Toggle is a box the player checks.
    pub struct Toggle;
    /// Dropdown lets the player pick one of its options.
    pub struct Dropdown;
    /// Layout loads a layout from the mod's content addon.
    pub struct Layout;
    /// List draws a scrolling window of keyed rows from one template.
    pub struct List;
    /// Menu shows its children only while its local surface is open.
    pub struct Menu;
    /// MenuClose dismisses the containing menu without a server event.
    pub struct MenuClose;
    /// DocumentInput edits a multiline draft and submits it whole.
    pub struct DocumentInput;
    /// DocumentOutput shows selectable, non-editable plain text.
    pub struct DocumentOutput;
}

/// Tag builds one element of kind K: each method sets a property and returns
/// the tag, and the tag stands wherever an element does.
pub struct Tag<K> {
    element: Element,
    kind: PhantomData<K>,
}

impl<K> Clone for Tag<K> {
    fn clone(&self) -> Self {
        Tag {
            element: self.element.clone(),
            kind: PhantomData,
        }
    }
}

impl<K> From<Tag<K>> for Element {
    fn from(tag: Tag<K>) -> Element {
        tag.element
    }
}

/// of returns the tag of an element of kind.
fn of<K>(kind: Kind) -> Tag<K> {
    let node = Node {
        kind,
        ..Default::default()
    };
    let element = Element {
        key: String::new(),
        node,
        children: Vec::new(),
        handlers: Handlers::default(),
        list_spec: None,
        roster_menu: None,
    };
    Tag {
        element,
        kind: PhantomData,
    }
}

/// panel returns a panel, which groups its children.
pub fn panel() -> Tag<tag::Panel> {
    of(Kind::Panel)
}

/// label returns a label, which shows text: its text, or the game's text for
/// its token in the player's language. A clock's time stands in for the text.
pub fn label() -> Tag<tag::Label> {
    of(Kind::Label)
}

/// text returns a label of plain text.
pub fn text(text: impl Into<String>) -> Tag<tag::Label> {
    label().text(text)
}

/// image returns an image, which shows the picture at its src in the game's
/// content, such as file://{images}/hud/icon.png.
pub fn image() -> Tag<tag::Image> {
    of(Kind::Image)
}

/// button returns a button, which holds its children and runs on_press with
/// the player who pressed it. Players press buttons while they have a cursor.
pub fn button() -> Tag<tag::Button> {
    of(Kind::Button)
}

/// hero returns a picture of a hero, by the game's hero id.
pub fn hero() -> Tag<tag::Hero> {
    of(Kind::HeroImage)
}

/// avatar returns the Steam picture of the player with its steam_id.
pub fn avatar() -> Tag<tag::Avatar> {
    of(Kind::Avatar)
}

/// entry returns a box the player types a line into.
pub fn entry() -> Tag<tag::Entry> {
    let mut tag = of(Kind::Input);
    tag.element.node.input = Some(NodeInput::TextEntry(TextEntry::default()));
    tag
}

/// slider returns a bar the player drags to a number from 0 to 1, or within
/// its range.
pub fn slider() -> Tag<tag::Slider> {
    let mut tag = of(Kind::Input);
    tag.element.node.input = Some(NodeInput::Slider(Slider::default()));
    tag
}

/// range returns a track with several named handles the player drags along
/// it, keeping the handles in order.
pub fn range() -> Tag<tag::Range> {
    let mut tag = of(Kind::Input);
    tag.element.node.input = Some(NodeInput::Range(Range::default()));
    tag
}

/// toggle returns a box the player checks.
pub fn toggle() -> Tag<tag::Toggle> {
    let mut tag = of(Kind::Input);
    tag.element.node.input = Some(NodeInput::Toggle(Toggle::default()));
    tag
}

/// dropdown returns a control that lets the player pick one of its options.
pub fn dropdown() -> Tag<tag::Dropdown> {
    let mut tag = of(Kind::Input);
    tag.element.node.input = Some(NodeInput::Dropdown(Dropdown::default()));
    tag
}

/// layout returns a layout loaded from the mod's content addon: src is its
/// path there, such as shop.xml.
pub fn layout() -> Tag<tag::Layout> {
    of(Kind::Layout)
}

/// list returns a virtualized scrolling list that draws only the window of
/// rows the player's screen requests from one row template.
pub fn list() -> Tag<tag::List> {
    let mut tag = of(Kind::List);
    tag.element.list_spec = Some(Box::default());
    tag
}

/// menu returns a surface whose visibility and focus stay local in the
/// player's game.
pub fn menu() -> Tag<tag::Menu> {
    let mut tag = of(Kind::Menu);
    tag.element.node.menu = Some(Menu::default());
    tag
}

/// menu_close returns a control that dismisses the menu holding it without a
/// server event.
pub fn menu_close() -> Tag<tag::MenuClose> {
    of(Kind::MenuClose)
}

/// document_input returns a multiline draft that submits its whole text when
/// the player presses its submit button.
pub fn document_input() -> Tag<tag::DocumentInput> {
    let mut tag = of(Kind::DocumentInput);
    tag.element.node.document_input = Some(DocumentInput::default());
    tag
}

/// document_output returns a selectable, non-editable plain text export of
/// up to 262,144 UTF-8 bytes.
pub fn document_output() -> Tag<tag::DocumentOutput> {
    of(Kind::DocumentOutput)
}

/// The properties every element takes.
impl<K> Tag<K> {
    /// key keeps the element's node in a list while the list changes: an
    /// element with the key it had before stays the same panel, wherever it
    /// stands in the list now.
    pub fn key(mut self, key: impl ToString) -> Self {
        self.element.key = key.to_string();
        self
    }

    /// class names the element's classes in the mod's sheets, separated by
    /// spaces.
    pub fn class(mut self, classes: &str) -> Self {
        self.element.node.classes = classes.split_whitespace().map(str::to_owned).collect();
        self
    }

    /// style lays out and paints the element.
    pub fn style(mut self, style: Style) -> Self {
        self.element.node.style = style;
        self
    }

    /// hover is drawn over the style while the pointer is over the element.
    /// An element with a hover style takes the pointer.
    pub fn hover(mut self, style: Style) -> Self {
        self.element.node.hover = spare(style);
        self
    }

    /// enter is the style the element starts from when it first shows; its
    /// style's transition eases it from there.
    pub fn enter(mut self, style: Style) -> Self {
        self.element.node.enter = spare(style);
        self
    }

    /// exit is the style the element eases to as it leaves.
    pub fn exit(mut self, style: Style) -> Self {
        self.element.node.exit = spare(style);
        self
    }

    /// cycle swings the element to another style and back while it shows,
    /// such as a pulse or a blink.
    pub fn cycle(mut self, cycle: Cycle) -> Self {
        self.element.node.cycle = spare(cycle);
        self
    }

    /// tooltip is the text the game's tooltip shows over the element.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.element.node.tooltip = text.into();
        self
    }

    /// item names an item by class name whose shop card shows over the
    /// element.
    pub fn item(mut self, name: &str) -> Self {
        self.element.node.item = item_id(name);
        self
    }

    /// ability names an ability by class name, such as ability_bebop_hook,
    /// whose window the game shows over the element, with the numbers of the
    /// hero of player, a hero that stands on the map.
    pub fn ability(mut self, name: &str, player: Player) -> Self {
        self.element.node.ability = item_id(name);
        self.element.node.ability_player = player.slot() as u32;
        self
    }

    /// hover_sound is the game's sound event played as the pointer enters.
    pub fn hover_sound(mut self, sound: impl Into<String>) -> Self {
        self.element.node.hover_sound = sound.into();
        self
    }

    /// measure names the element in the placement reports of
    /// follow_placement.
    pub fn measure(mut self, name: impl Into<String>) -> Self {
        self.element.node.measure = name.into();
        self
    }

    /// hide_in_chat hides the element while the player has the game's chat
    /// box open.
    pub fn hide_in_chat(mut self, hide: bool) -> Self {
        self.element.node.hide_in_chat = hide;
        self
    }

    /// speaking shows the element only while the player hears speaker on
    /// voice chat, and for a moment after. The player's game shows and hides
    /// it, so voices starting and stopping draw nothing again.
    pub fn speaking(mut self, speaker: Player) -> Self {
        let name = speaker
            .connection()
            .map(|held| held.name)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| format!("#{}", speaker.slot()));
        self.element.node.speaking = name;
        self
    }

    /// held adds children to the element.
    fn held(mut self, children: impl Children) -> Self {
        self.element.children.push(children.slot().0);
        self
    }
}

impl Tag<tag::Panel> {
    /// child adds to the panel an element, or a list of them: a Vec, an
    /// iterator, or an Option, which adds one or none.
    pub fn child(self, children: impl Children) -> Self {
        self.held(children)
    }
}

impl Tag<tag::Label> {
    /// text is the label's text.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.element.node.text = text.into();
        self
    }

    /// token names the game's localized text to show in place of the text,
    /// such as #Citadel_HeroName_Haze.
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.element.node.token = token.into();
        self
    }

    /// variable fills the {s:name} place in the token's text with value.
    pub fn variable(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let entry = NodeVariablesEntry {
            key: name.into(),
            value: value.into(),
        };
        self.element
            .node
            .variables
            .retain(|held| held.key != entry.key);
        self.element.node.variables.push(entry);
        self.element
            .node
            .variables
            .sort_by(|a, b| a.key.cmp(&b.key));
        self
    }

    /// clock counts a time in the player's game, so the mod draws it once and
    /// not every second.
    pub fn clock(mut self, clock: Clock) -> Self {
        self.element.node.clock = Some(clock);
        self
    }
}

impl Tag<tag::Image> {
    /// src is the image's path in the game's content.
    pub fn src(mut self, src: impl Into<String>) -> Self {
        self.element.node.image = src.into();
        self
    }

    /// scaling fits the picture into the image's box.
    pub fn scaling(mut self, scaling: Scaling) -> Self {
        self.element.node.scaling = scaling;
        self
    }
}

impl Tag<tag::Button> {
    /// child adds to the button an element, or a list of them, as a panel's
    /// child does.
    pub fn child(self, children: impl Children) -> Self {
        self.held(children)
    }

    /// on_press runs handler on the mod with the player who pressed the
    /// button: a method of the mod, such as Self::ready, or a closure that
    /// takes the mod and the player.
    pub fn on_press<M>(mut self, handler: impl Pressed<M>) -> Self {
        self.element.handlers.press = Some(handler.press());
        self
    }

    /// sound is the game's sound event the press plays, such as
    /// UI.MainMenu.Activate.
    pub fn sound(mut self, sound: impl Into<String>) -> Self {
        self.element.node.sound = sound.into();
        self
    }

    /// disabled makes the button take no presses.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// focus_order places the button in the game's keyboard and controller
    /// navigation order, lowest first; zero leaves it to the game's order.
    pub fn focus_order(mut self, order: u32) -> Self {
        self.element.node.focus_order = order;
        self
    }

    /// initial_focus gives the button the keyboard when the menu holding it
    /// opens.
    pub fn initial_focus(mut self, initial: bool) -> Self {
        self.element.node.initial_focus = initial;
        self
    }

    /// submits makes Enter in an entry of the button's menu press it.
    pub fn submits(mut self, submits: bool) -> Self {
        self.element.node.submits = submits;
        self
    }
}

impl Tag<tag::Hero> {
    /// id is the hero's id, as a pawn's hero and HEROES give it.
    pub fn id(mut self, hero: u32) -> Self {
        self.element.node.hero = hero as i32;
        self
    }

    /// look is which of the game's pictures of the hero to show.
    pub fn look(mut self, look: HeroLook) -> Self {
        self.element.node.hero_look = look;
        self
    }

    /// scaling fits the picture into the element's box.
    pub fn scaling(mut self, scaling: Scaling) -> Self {
        self.element.node.scaling = scaling;
        self
    }
}

impl Tag<tag::Avatar> {
    /// steam_id is whose picture the avatar shows.
    pub fn steam_id(mut self, steam_id: u64) -> Self {
        self.element.node.steam_id = steam_id;
        self
    }
}

impl Tag<tag::Entry> {
    /// input returns the entry's control.
    fn input(&mut self) -> &mut TextEntry {
        match &mut self.element.node.input {
            Some(NodeInput::TextEntry(input)) => input,
            _ => unreachable!("an entry holds a text entry"),
        }
    }

    /// value is the entry's text.
    pub fn value(mut self, text: impl Into<String>) -> Self {
        self.input().text = text.into();
        self
    }

    /// placeholder is the faint text the entry shows empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.input().placeholder = text.into();
        self
    }

    /// max_length is the entry's limit in characters, 100 unless set, and at
    /// most 240 bytes of text.
    pub fn max_length(mut self, characters: u32) -> Self {
        self.input().max_length = characters;
        self
    }

    /// disabled makes the entry take no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// focus_order places the entry in the game's keyboard and controller
    /// navigation order, lowest first; zero leaves it to the game's order.
    pub fn focus_order(mut self, order: u32) -> Self {
        self.element.node.focus_order = order;
        self
    }

    /// initial_focus gives the entry the keyboard when the menu holding it
    /// opens.
    pub fn initial_focus(mut self, initial: bool) -> Self {
        self.element.node.initial_focus = initial;
        self
    }

    /// on_change runs handler on the mod with the player and the text they
    /// typed.
    pub fn on_change<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &str) + 'static,
    ) -> Self {
        self.element.handlers.text = Some(Rc::new(move |m, player, text| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, text);
            }
        }));
        self
    }
}

impl Tag<tag::Slider> {
    /// input returns the slider's control.
    fn input(&mut self) -> &mut Slider {
        match &mut self.element.node.input {
            Some(NodeInput::Slider(input)) => input,
            _ => unreachable!("a slider holds a slider"),
        }
    }

    /// value is the slider's number.
    pub fn value(mut self, value: f32) -> Self {
        self.input().value = value;
        self
    }

    /// range is the least and the greatest number; unset, it is 0 to 1.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        let input = self.input();
        (input.min, input.max) = (min, max);
        self
    }

    /// step is the distance between the stops the slider stops at.
    pub fn step(mut self, step: f32) -> Self {
        self.input().step = step;
        self
    }

    /// disabled makes the slider take no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// focus_order places the slider in the game's keyboard and controller
    /// navigation order, lowest first; zero leaves it to the game's order.
    pub fn focus_order(mut self, order: u32) -> Self {
        self.element.node.focus_order = order;
        self
    }

    /// initial_focus gives the slider the keyboard when the menu holding it
    /// opens.
    pub fn initial_focus(mut self, initial: bool) -> Self {
        self.element.node.initial_focus = initial;
        self
    }

    /// on_change runs handler on the mod with the player and the number they
    /// dragged to.
    pub fn on_change<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, f32) + 'static,
    ) -> Self {
        self.element.handlers.number = Some(Rc::new(move |m, player, value| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, value);
            }
        }));
        self
    }

    /// on_wheel runs handler on the mod with the player and each step of the
    /// wheel they turn over the slider.
    pub fn on_wheel<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &Wheel) + 'static,
    ) -> Self {
        self.element.handlers.wheel = Some(Rc::new(move |m, player, wheel| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, wheel);
            }
        }));
        self
    }
}

impl Tag<tag::Range> {
    /// input returns the range's control.
    fn input(&mut self) -> &mut Range {
        match &mut self.element.node.input {
            Some(NodeInput::Range(input)) => input,
            _ => unreachable!("a range holds a range"),
        }
    }

    /// handle appends one named handle to the range, in order along the track.
    pub fn handle(mut self, name: impl Into<String>, value: f32) -> Self {
        self.input().handles.push(RangeHandle {
            name: name.into(),
            value,
        });
        self
    }

    /// handles sets the range's named handles in order along the track.
    pub fn handles(mut self, handles: impl IntoIterator<Item = RangeHandle>) -> Self {
        self.input().handles = handles.into_iter().collect();
        self
    }

    /// range sets the least and greatest values along the track; unset, it is
    /// 0 to 1.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        let input = self.input();
        (input.min, input.max) = (min, max);
        self
    }

    /// min sets the least value along the track.
    pub fn min(mut self, min: f32) -> Self {
        self.input().min = min;
        self
    }

    /// max sets the greatest value along the track.
    pub fn max(mut self, max: f32) -> Self {
        self.input().max = max;
        self
    }

    /// step is the distance between stops along the track; zero lets handles
    /// stop anywhere.
    pub fn step(mut self, step: f32) -> Self {
        self.input().step = step;
        self
    }

    /// disabled makes the range take no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// focus_order places the range in the game's keyboard and controller
    /// navigation order, lowest first; zero leaves it to the game's order.
    pub fn focus_order(mut self, order: u32) -> Self {
        self.element.node.focus_order = order;
        self
    }

    /// initial_focus gives the range the keyboard when the menu holding it
    /// opens.
    pub fn initial_focus(mut self, initial: bool) -> Self {
        self.element.node.initial_focus = initial;
        self
    }

    /// on_change runs handler on the mod with the player and every handle's
    /// value in order when the player releases a handle or steps it.
    pub fn on_change<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &[f32]) + 'static,
    ) -> Self {
        self.element.handlers.range_change = Some(Rc::new(move |m, player, values| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, values);
            }
        }));
        self
    }

    /// on_move runs handler on the mod with the player and every handle's
    /// value in order while the player drags a handle.
    pub fn on_move<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &[f32]) + 'static,
    ) -> Self {
        self.element.handlers.range_move = Some(Rc::new(move |m, player, values| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, values);
            }
        }));
        self
    }

    /// on_hold runs handler on the mod with the player, the handle's name and
    /// its phase when the player takes, releases or cancels a handle.
    pub fn on_hold<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &str, ActionPhase) + 'static,
    ) -> Self {
        self.element.handlers.range_hold = Some(Rc::new(move |m, player, handle, phase| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, handle, phase);
            }
        }));
        self
    }
}

impl Tag<tag::Toggle> {
    /// text labels the toggle.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.element.node.text = text.into();
        self
    }

    /// on checks the box.
    pub fn on(mut self, on: bool) -> Self {
        self.element.node.input = Some(NodeInput::Toggle(Toggle { on }));
        self
    }

    /// disabled makes the toggle take no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// focus_order places the toggle in the game's keyboard and controller
    /// navigation order, lowest first; zero leaves it to the game's order.
    pub fn focus_order(mut self, order: u32) -> Self {
        self.element.node.focus_order = order;
        self
    }

    /// initial_focus gives the toggle the keyboard when the menu holding it
    /// opens.
    pub fn initial_focus(mut self, initial: bool) -> Self {
        self.element.node.initial_focus = initial;
        self
    }

    /// on_change runs handler on the mod with the player and whether they
    /// checked the box.
    pub fn on_change<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, bool) + 'static,
    ) -> Self {
        self.element.handlers.on = Some(Rc::new(move |m, player, on| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, on);
            }
        }));
        self
    }
}

impl Tag<tag::Dropdown> {
    /// input returns the dropdown's control.
    fn input(&mut self) -> &mut Dropdown {
        match &mut self.element.node.input {
            Some(NodeInput::Dropdown(input)) => input,
            _ => unreachable!("a dropdown holds a dropdown"),
        }
    }

    /// options are the choices, in order.
    pub fn options<T: Into<String>>(mut self, options: impl IntoIterator<Item = T>) -> Self {
        self.input().options = options.into_iter().map(Into::into).collect();
        self
    }

    /// selected is the index of the chosen option.
    pub fn selected(mut self, index: usize) -> Self {
        self.input().selected = index as u32;
        self
    }

    /// disabled makes the dropdown take no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// focus_order places the dropdown in the game's keyboard and controller
    /// navigation order, lowest first; zero leaves it to the game's order.
    pub fn focus_order(mut self, order: u32) -> Self {
        self.element.node.focus_order = order;
        self
    }

    /// initial_focus gives the dropdown the keyboard when the menu holding it
    /// opens.
    pub fn initial_focus(mut self, initial: bool) -> Self {
        self.element.node.initial_focus = initial;
        self
    }

    /// on_change runs handler on the mod with the player and the index of the
    /// option they picked.
    pub fn on_change<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, usize) + 'static,
    ) -> Self {
        self.element.handlers.choice = Some(Rc::new(move |m, player, index| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, index);
            }
        }));
        self
    }
}

impl Tag<tag::Layout> {
    /// src is the layout's path in the mod's content addon.
    pub fn src(mut self, src: impl Into<String>) -> Self {
        self.element.node.layout = src.into();
        self
    }

    /// data is the JSON text the layout's script reads with Modlock.data.
    pub fn data(mut self, json: impl Into<String>) -> Self {
        self.element.node.data = json.into();
        self
    }

    /// on_action runs handler on the mod with the player, the action and the
    /// payload, as JSON text, of each press the layout's script sends.
    pub fn on_action<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &str, &str) + 'static,
    ) -> Self {
        self.element.handlers.action = Some(Rc::new(move |m, player, action, payload| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, action, payload);
            }
        }));
        self
    }

    /// bind attaches a [`PanelBinding`] to the named panel within the layout,
    /// sorting bindings by panel id for deterministic draws.
    pub fn bind(mut self, panel: impl Into<String>, mut binding: PanelBinding) -> Self {
        let panel = panel.into();
        binding.wire.panel = panel.clone();
        self.element
            .node
            .bindings
            .retain(|held| held.panel != panel);
        self.element.node.bindings.push(binding.wire);
        self.element
            .node
            .bindings
            .sort_by(|a, b| a.panel.cmp(&b.panel));
        match binding.on_press {
            Some(press) => {
                self.element.handlers.bound.insert(panel, press);
            }
            None => {
                self.element.handlers.bound.remove(&panel);
            }
        }
        self
    }

    /// bindings attaches an iterator of `(panel, PanelBinding)` pairs to the
    /// layout.
    pub fn bindings<K: Into<String>>(
        mut self,
        bindings: impl IntoIterator<Item = (K, PanelBinding)>,
    ) -> Self {
        for (panel, binding) in bindings {
            self = self.bind(panel, binding);
        }
        self
    }
}

impl Tag<tag::List> {
    /// spec returns the list's configuration.
    fn spec(&mut self) -> &mut ListSpec {
        self.element
            .list_spec
            .get_or_insert_with(Box::<ListSpec>::default)
    }

    /// row_height sets each row's height in layout pixels (1 to 1000).
    pub fn row_height(mut self, height: f32) -> Self {
        self.spec().row_height = height;
        self
    }

    /// row sets the single-root template element drawn for every visible row.
    pub fn row(mut self, template: impl Into<Element>) -> Self {
        self.spec().template = Some(template.into());
        self
    }

    /// rows sets the pre-ordered [`Rows`] collection the list slices its
    /// window from.
    pub fn rows(mut self, rows: Rows) -> Self {
        self.spec().rows = rows;
        self
    }

    /// selected names the key of the row drawn with `selected_style`.
    pub fn selected(mut self, key: impl Into<String>) -> Self {
        self.spec().selected = key.into();
        self
    }

    /// focus_style lays a style over the focused row's own style.
    pub fn focus_style(mut self, style: Style) -> Self {
        self.spec().focus_style = Some(style);
        self
    }

    /// selected_style lays a style over the selected row's own style.
    pub fn selected_style(mut self, style: Style) -> Self {
        self.spec().selected_style = Some(style);
        self
    }

    /// on_change runs handler on the mod with the player and the key of the
    /// row they chose.
    pub fn on_change<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &str) + 'static,
    ) -> Self {
        self.element.handlers.row = Some(Rc::new(move |m, player, key| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, key);
            }
        }));
        self
    }
}

impl Tag<tag::Menu> {
    /// config returns the menu's configuration.
    fn config(&mut self) -> &mut Menu {
        self.element.node.menu.get_or_insert_with(Menu::default)
    }

    /// child adds to the menu an element, or a list of them, shown while the
    /// menu is open.
    pub fn child(self, children: impl Children) -> Self {
        self.held(children)
    }

    /// mode selects how the game's scoreboard input affects the menu.
    pub fn mode(mut self, mode: MenuMode) -> Self {
        self.config().mode = mode;
        self
    }

    /// open_label names the optional opener button shown while the menu's
    /// children are hidden.
    pub fn open_label(mut self, label: impl Into<String>) -> Self {
        self.config().open_label = label.into();
        self
    }

    /// open_request opens the menu once when it advances to a higher
    /// positive number within this menu's lifetime.
    pub fn open_request(mut self, request: u32) -> Self {
        self.config().open_request = request;
        self
    }

    /// priority orders this mod's own menus: a request waits while an open
    /// menu has a higher priority, and otherwise replaces it.
    pub fn priority(mut self, priority: i32) -> Self {
        self.config().priority = priority;
        self
    }
}

impl Tag<tag::MenuClose> {
    /// child adds to the dismiss control an element, or a list of them.
    pub fn child(self, children: impl Children) -> Self {
        self.held(children)
    }
}

impl Tag<tag::DocumentInput> {
    /// config returns the document input's configuration.
    fn config(&mut self) -> &mut DocumentInput {
        self.element
            .node
            .document_input
            .get_or_insert_with(DocumentInput::default)
    }

    /// placeholder is the faint text shown when the draft is empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.config().placeholder = text.into();
        self
    }

    /// submit_label names the submit button; empty means "Submit".
    pub fn submit_label(mut self, label: impl Into<String>) -> Self {
        self.config().submit_label = label.into();
        self
    }

    /// disabled suspends editing and submission.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.element.node.disabled = disabled;
        self
    }

    /// on_submit runs handler on the mod with the player and each whole
    /// document that arrives.
    pub fn on_submit<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, &str) + 'static,
    ) -> Self {
        self.element.handlers.document_submit = Some(Rc::new(move |m, player, text| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, text);
            }
        }));
        self
    }

    /// on_failure runs handler on the mod with the player and why a
    /// submission ended without a document.
    pub fn on_failure<M: 'static>(
        mut self,
        handler: impl Fn(&mut M, Player, DocumentFailure) + 'static,
    ) -> Self {
        self.element.handlers.document_failure = Some(Rc::new(move |m, player, reason| {
            if let Some(m) = m.downcast_mut::<M>() {
                handler(m, player, reason);
            }
        }));
        self
    }
}

impl Tag<tag::DocumentOutput> {
    /// text is the plain, selectable document text, up to 262,144 UTF-8
    /// bytes.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.element.node.document_text = text.into();
        self
    }
}
