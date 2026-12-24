//! What is drawn on a canvas is nothing to a screen reader or to somebody who uses Tab. So every button and slider that
//! is drawn has an invisible twin of real HTML in the same place, and what happens to the twin happens to the button.

use super::js;
use egui::accesskit::{Action, ActionRequest, Node, NodeId, Role, Toggled, TreeId, TreeUpdate};
use egui::Event;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};
use web_time::{Duration, Instant};

/// Often enough for a person, seldom enough to cost nothing.
const OFTEN: Duration = Duration::from_millis(200);

#[derive(Clone, PartialEq)]
struct Look {
    tag: &'static str,
    label: String,
    on: Option<bool>,
    value: String,
    area: [i32; 4],
}

struct Twin {
    element: HtmlElement,
    look: Look,
}

pub struct Mirror {
    room: Element,
    twins: HashMap<NodeId, Twin>,
    looked: Option<Instant>,
    wishes: Rc<RefCell<Vec<Event>>>,
}

fn wish(action: Action, target_node: NodeId) -> Event {
    Event::AccessKitActionRequest(ActionRequest { action, target_tree: TreeId::ROOT, target_node, data: None })
}

fn look(node: &Node) -> Option<Look> {
    let tag = match node.role() {
        Role::Button | Role::CheckBox | Role::RadioButton | Role::Link => "button",
        Role::Slider => "div",
        Role::Label => "p",
        _ => return None,
    };
    let area = node.bounds()?;
    Some(Look {
        tag,
        label: node.label().or(node.value()).unwrap_or_default().to_string(),
        on: node.toggled().map(|on| on == Toggled::True),
        value: node.numeric_value().map_or(String::new(), |value| if value <= 1.0 { format!("{:.0}%", value * 100.0) } else { studio::queue::clock(value) }),
        area: [area.x0, area.y0, area.x1 - area.x0, area.y1 - area.y0].map(|side| side as i32),
    })
}

impl Mirror {
    pub fn new(room: Element) -> Self {
        let wishes: Rc<RefCell<Vec<Event>>> = Rc::default();
        for (name, action) in [("click", Action::Click), ("focusin", Action::Focus), ("focusout", Action::Blur)] {
            let wishes = wishes.clone();
            js::on(&room, name, move |event: web_sys::Event| {
                let twin = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                if let Some(id) = twin.and_then(|twin| twin.get_attribute("data-twin")).and_then(|id| id.parse().ok()) {
                    wishes.borrow_mut().push(wish(action, NodeId(id)));
                }
            });
        }
        Self { room, twins: HashMap::new(), looked: None, wishes }
    }

    /// What was done to the twins since the last time.
    pub fn wishes(&self) -> Vec<Event> {
        self.wishes.take()
    }

    /// Once a picture, with everything that was drawn.
    pub fn show(&mut self, tree: &TreeUpdate) {
        if self.looked.is_some_and(|looked| looked.elapsed() < OFTEN) {
            return;
        }
        self.looked = Some(Instant::now());
        let mut now: Vec<(NodeId, Look)> =
            tree.nodes.iter().filter_map(|(id, node)| Some((*id, look(node)?))).filter(|(_, look)| !look.label.is_empty()).collect();
        // They are drawn in any order, and read from the top left on.
        now.sort_by_key(|(_, look)| (look.area[1] / 40, look.area[0]));
        self.twins.retain(|id, twin| {
            let stays = now.iter().any(|(new, look)| new == id && look.tag == twin.look.tag);
            if !stays {
                twin.element.remove();
            }
            stays
        });
        for (id, look) in now {
            match self.twins.get_mut(&id) {
                Some(twin) if twin.look == look => {}
                Some(twin) => {
                    dress(&twin.element, &look);
                    twin.look = look;
                }
                None => {
                    let Some(element) = self.make(id, &look) else { continue };
                    self.twins.insert(id, Twin { element, look });
                }
            }
        }
    }

    fn make(&self, id: NodeId, look: &Look) -> Option<HtmlElement> {
        let element: HtmlElement = js::document().create_element(look.tag).ok()?.unchecked_into();
        if look.tag == "div" {
            let _ = element.set_attribute("role", "slider");
            let _ = element.set_attribute("tabindex", "0");
        }
        let _ = element.set_attribute("data-twin", &id.0.to_string());
        dress(&element, look);
        self.room.append_child(&element).ok()?;
        Some(element)
    }
}

fn dress(element: &HtmlElement, look: &Look) {
    let [left, top, wide, high] = look.area;
    let _ = element.set_attribute("style", &format!("left:{left}px;top:{top}px;width:{wide}px;height:{high}px"));
    match look.tag {
        "p" => element.set_text_content(Some(&look.label)),
        _ => drop(element.set_attribute("aria-label", &look.label)),
    }
    match look.on {
        Some(on) => drop(element.set_attribute("aria-pressed", if on { "true" } else { "false" })),
        None => drop(element.remove_attribute("aria-pressed")),
    }
    if look.tag == "div" {
        let _ = element.set_attribute("aria-valuetext", &look.value);
    }
}
