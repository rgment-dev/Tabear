use std::collections::VecDeque;

use linkunbound_core::intercept::{interface_of, is_terminal, terminal_is_on_a_link};

const DEEPEST: usize = 80;
/// The page of an app is a few steps from its window; past this many it has none of its own.
const NEAREST: usize = 400;
/// A title bar and a row of tools over the page.
const OVER_THE_PAGE: f64 = 60.0;
const ROUNDING: f64 = 2.0;

/// What one thing on the screen is, and what holds it: nothing of what it says.
pub struct Read<E> {
    pub role: String,
    /// The names the page gives it, for its looks.
    pub classes: Vec<String>,
    pub holder: Option<E>,
}

#[derive(Clone, Copy)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub fn area(self) -> f64 {
        self.width * self.height
    }
}

pub trait Element: Sized {
    fn read(&self) -> Option<Read<Self>>;
    fn within(&self) -> Vec<Self>;
    /// Only for a link and for the page that holds it.
    fn address(&self) -> Option<String>;
    fn size(&self) -> Option<Size>;
}

/// Whether what was found is a link a terminal paints, told on the way up to the terminal.
#[derive(Default)]
struct Painted {
    over_a_link: bool,
    in_a_terminal: Option<bool>,
}

impl Painted {
    fn is_told_by(&mut self, classes: &[String]) -> bool {
        if self.in_a_terminal.is_some() {
            return false;
        }
        let classes: Vec<&str> = classes.iter().map(String::as_str).collect();
        self.over_a_link |= terminal_is_on_a_link(&classes);
        self.in_a_terminal = is_terminal(&classes);
        self.over_a_link && self.in_a_terminal == Some(true)
    }
}

/// `Debug` only in the tests: the address must not find its way into a log or a panic message.
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub enum Goes {
    To(String),
    /// A terminal paints its links: that there is one is known, and where it leads is not.
    WhereTheTerminalSays,
}

/// The page a link belongs to, and where the link goes.
pub struct Link<E> {
    pub page: String,
    pub goes: Goes,
    pub document: E,
}

/// The link that holds what was found. Nothing when it is part of a text being written: there a
/// click moves the caret.
pub fn link_around<E: Element>(found: E, too_late: impl Fn() -> bool) -> Option<Link<E>> {
    let mut here = found;
    let mut goes = None;
    let mut painted = Painted::default();
    for _ in 0..DEEPEST {
        if too_late() {
            return None;
        }
        let read = here.read()?;
        match read.role.as_str() {
            "AXLink" if goes.is_none() => goes = Some(Goes::To(here.address()?)),
            "AXTextArea" | "AXTextField" | "AXComboBox" => return None,
            "AXWebArea" => {
                // Without a link below, whose page it is does not matter.
                goes.as_ref()?;
                if let Some(page) = here.address() {
                    return goes.map(|goes| Link {
                        page,
                        goes,
                        document: here,
                    });
                }
            }
            _ if goes.is_none() && painted.is_told_by(&read.classes) => {
                goes = Some(Goes::WhereTheTerminalSays);
            }
            _ => {}
        }
        here = read.holder?;
    }
    None
}

/// Whether this holds other things, rather than being one of them.
pub fn is_a_block(role: &str) -> bool {
    [
        "AXCell",
        "AXGroup",
        "AXList",
        "AXOutline",
        "AXRow",
        "AXScrollArea",
        "AXTable",
        "AXWebArea",
        "AXWindow",
    ]
    .contains(&role)
}

/// Whether a page is the main one of its window: no other holds it, and it covers the window.
pub fn is_main<E: Element>(document: &E) -> bool {
    let Some(size) = document.size() else {
        return false;
    };
    let mut holder = document.read().and_then(|read| read.holder);
    for _ in 0..DEEPEST {
        let Some((here, read)) = holder.and_then(|here| here.read().map(|read| (here, read)))
        else {
            return false;
        };
        match read.role.as_str() {
            "AXWebArea" if here.address().is_some() => return false,
            "AXWindow" => return here.size().is_some_and(|window| covers(size, window)),
            _ => holder = read.holder,
        }
    }
    false
}

/// Where the main page of a window is served from: from the window down to the first pages with an
/// address, and not into them. Never the whole address.
pub fn origin_below<E: Element>(window: E, too_late: impl Fn() -> bool) -> Option<String> {
    let room = window.size()?;
    let mut near = VecDeque::from([window]);
    for _ in 0..NEAREST {
        let here = near.pop_front().filter(|_| !too_late())?;
        let is_a_page = here.read().is_some_and(|read| read.role == "AXWebArea");
        if let Some(page) = is_a_page.then(|| here.address()).flatten() {
            let is_main = here.size().is_some_and(|size| covers(size, room));
            match interface_of(&page).filter(|_| is_main) {
                Some(origin) => return Some(origin),
                None => continue,
            }
        }
        let left = NEAREST.saturating_sub(near.len());
        near.extend(here.within().into_iter().take(left));
    }
    None
}

fn covers(page: Size, window: Size) -> bool {
    page.width >= window.width - ROUNDING && page.height >= window.height - OVER_THE_PAGE
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;

    const PAGE: &str = "http://localhost:3000/notes";
    const OUTER: &str = "http://localhost:3000/shell";
    const URL: &str = "https://example.com/a";

    #[derive(Clone, Copy)]
    struct Node {
        role: &'static str,
        classes: &'static [&'static str],
        address: Option<&'static str>,
        size: Option<Size>,
        readable: bool,
    }

    impl Node {
        fn at(self, address: &'static str) -> Self {
            Self {
                address: Some(address),
                ..self
            }
        }

        fn classed(self, classes: &'static [&'static str]) -> Self {
            Self { classes, ..self }
        }

        fn sized(self, width: f64, height: f64) -> Self {
            Self {
                size: Some(Size { width, height }),
                ..self
            }
        }

        fn unreadable(self) -> Self {
            Self {
                readable: false,
                ..self
            }
        }
    }

    fn node(role: &'static str) -> Node {
        Node {
            role,
            classes: &[],
            address: None,
            size: None,
            readable: true,
        }
    }

    fn text() -> Node {
        node("AXStaticText")
    }

    fn group() -> Node {
        node("AXGroup")
    }

    fn link() -> Node {
        node("AXLink").at(URL)
    }

    fn page() -> Node {
        node("AXWebArea").at(PAGE)
    }

    #[derive(Clone)]
    struct Fake {
        nodes: Rc<[Node]>,
        here: usize,
        last_holds_itself: bool,
        addresses_asked: Rc<RefCell<Vec<usize>>>,
    }

    impl Element for Fake {
        fn read(&self) -> Option<Read<Self>> {
            let node = self.nodes[self.here];
            let above = if self.here + 1 < self.nodes.len() {
                Some(self.here + 1)
            } else {
                self.last_holds_itself.then_some(self.here)
            };
            node.readable.then(|| Read {
                role: node.role.to_owned(),
                classes: node.classes.iter().map(ToString::to_string).collect(),
                holder: above.map(|here| Self {
                    here,
                    ..self.clone()
                }),
            })
        }

        fn within(&self) -> Vec<Self> {
            let below = self.here.checked_sub(1);
            below
                .map(|here| Self {
                    here,
                    ..self.clone()
                })
                .into_iter()
                .collect()
        }

        fn address(&self) -> Option<String> {
            self.addresses_asked.borrow_mut().push(self.here);
            self.nodes[self.here].address.map(str::to_owned)
        }

        fn size(&self) -> Option<Size> {
            self.nodes[self.here].size
        }
    }

    fn innermost_first(nodes: &[Node]) -> Fake {
        Fake {
            nodes: nodes.into(),
            here: 0,
            last_holds_itself: false,
            addresses_asked: Rc::default(),
        }
    }

    fn going_round() -> Fake {
        Fake {
            last_holds_itself: true,
            ..innermost_first(&[group()])
        }
    }

    fn under(groups: usize, top: &[Node]) -> Vec<Node> {
        let mut nodes = vec![group(); groups];
        nodes.extend_from_slice(top);
        nodes
    }

    fn found(nodes: &[Node]) -> Option<(String, Goes, usize)> {
        link_around(innermost_first(nodes), || false)
            .map(|link| (link.page, link.goes, link.document.here))
    }

    fn leads(page: &str, url: &str, document: usize) -> Option<(String, Goes, usize)> {
        Some((page.to_owned(), Goes::To(url.to_owned()), document))
    }

    fn a_terminal_says(page: &str, document: usize) -> Option<(String, Goes, usize)> {
        Some((page.to_owned(), Goes::WhereTheTerminalSays, document))
    }

    fn canvas() -> Node {
        node("AXImage").classed(&["xterm-link-layer"])
    }

    fn screen_over_a_link() -> Node {
        group().classed(&["xterm-screen", "xterm-cursor-pointer"])
    }

    fn terminal() -> Node {
        group().classed(&["terminal", "xterm", "focus"])
    }

    #[test]
    fn a_link_on_a_page_is_told_with_the_page_that_holds_it() {
        let cases: [(&str, &[Node], usize); 4] = [
            ("the link itself", &[link(), page()], 1),
            (
                "text inside the link",
                &[text(), group(), link(), page()],
                3,
            ),
            (
                "a link deep in the page",
                &[link(), group(), group(), page()],
                3,
            ),
            (
                "a page held by a window",
                &[link(), page(), node("AXWindow")],
                1,
            ),
        ];
        for (case, nodes, document) in cases {
            assert_eq!(found(nodes), leads(PAGE, URL, document), "{case}");
        }
    }

    #[test]
    fn what_is_no_link_or_has_nowhere_to_go_is_let_be() {
        let cases: [(&str, &[Node]); 5] = [
            ("plain text", &[text(), group(), page()]),
            ("a link with no address", &[node("AXLink"), page()]),
            (
                "a link with no address inside one with it",
                &[node("AXLink"), link(), page()],
            ),
            ("a link on no page", &[link(), group(), node("AXWindow")]),
            (
                "a link on a page with no address",
                &[link(), node("AXWebArea")],
            ),
        ];
        for (case, nodes) in cases {
            assert_eq!(found(nodes), None, "{case}");
        }
    }

    #[test]
    fn a_link_in_a_text_being_written_is_let_be() {
        for role in ["AXTextArea", "AXTextField", "AXComboBox"] {
            let around = [text(), link(), node(role), page()];
            assert_eq!(found(&around), None, "a link inside {role}");
            let within = [text(), node(role), link(), page()];
            assert_eq!(found(&within), None, "{role} inside a link");
        }
    }

    #[test]
    fn a_text_being_written_that_holds_the_page_does_not_discount_its_links() {
        for role in ["AXTextArea", "AXTextField", "AXComboBox"] {
            let nodes = [link(), page(), node(role)];
            assert_eq!(found(&nodes), leads(PAGE, URL, 1), "{role}");
        }
    }

    #[test]
    fn an_address_is_asked_of_the_link_and_of_its_page_and_of_nothing_else() {
        let written = node("AXTextArea").at(OUTER);
        let cases: [(&str, &[Node], &[usize]); 6] = [
            (
                "a link",
                &[text().at(OUTER), group().at(OUTER), link(), group(), page()],
                &[2, 4],
            ),
            ("a link in another", &[link(), link(), page()], &[0, 2]),
            ("no link", &[text(), group(), page()], &[]),
            ("a text being written", &[text(), written, page()], &[]),
            ("a text inside a link", &[written, link(), page()], &[]),
            (
                "a terminal",
                &[
                    canvas().at(OUTER),
                    screen_over_a_link().at(OUTER),
                    terminal().at(OUTER),
                    page(),
                ],
                &[3],
            ),
        ];
        for (case, nodes, expected) in cases {
            let found = innermost_first(nodes);
            let asked = Rc::clone(&found.addresses_asked);
            let _ = link_around(found, || false);
            assert_eq!(*asked.borrow(), expected, "{case}");
        }
    }

    #[test]
    fn a_link_a_terminal_paints_is_told_with_the_page_that_holds_the_terminal() {
        let cases: [(&str, &[Node], usize); 4] = [
            (
                "painted on a canvas",
                &[canvas(), screen_over_a_link(), terminal(), page()],
                3,
            ),
            (
                "written in rows",
                &[text(), group(), screen_over_a_link(), terminal(), page()],
                4,
            ),
            (
                "marked on the whole terminal",
                &[
                    canvas(),
                    group().classed(&["xterm-screen"]),
                    group().classed(&["terminal", "xterm", "xterm-cursor-pointer"]),
                    page(),
                ],
                3,
            ),
            (
                "on a page inside another",
                &[
                    canvas(),
                    screen_over_a_link(),
                    terminal(),
                    page(),
                    node("AXWebArea").at(OUTER),
                ],
                3,
            ),
        ];
        for (case, nodes, document) in cases {
            assert_eq!(found(nodes), a_terminal_says(PAGE, document), "{case}");
        }
    }

    #[test]
    fn a_terminal_with_the_pointer_on_no_link_is_let_be() {
        let hand = group().classed(&["cursor-pointer", "xterm-cursor-pointer"]);
        let card = group().classed(&["card", "xterm-hover"]);
        let whole = group().classed(&["xterm", "xterm-cursor-pointer"]);
        let cases: [(&str, &[Node]); 6] = [
            (
                "words",
                &[
                    canvas(),
                    group().classed(&["xterm-screen"]),
                    terminal(),
                    page(),
                ],
            ),
            ("the mark on something else", &[text(), hand, page()]),
            (
                "the mark on what holds the terminal",
                &[canvas(), terminal(), hand, page()],
            ),
            ("what the app shows over it", &[text(), card, whole, page()]),
            (
                "where it is written",
                &[
                    node("AXTextField"),
                    screen_over_a_link(),
                    terminal(),
                    page(),
                ],
            ),
            (
                "a terminal on no page",
                &[canvas(), screen_over_a_link(), terminal(), node("AXWindow")],
            ),
        ];
        for (case, nodes) in cases {
            assert_eq!(found(nodes), None, "{case}");
        }
    }

    #[test]
    fn a_link_with_an_address_inside_a_terminal_goes_there() {
        let nodes = [text(), link(), screen_over_a_link(), terminal(), page()];
        assert_eq!(found(&nodes), leads(PAGE, URL, 4));
    }

    #[test]
    fn a_page_with_no_address_is_passed_over_for_the_one_above() {
        let nodes = [link(), node("AXWebArea"), group(), page()];
        assert_eq!(found(&nodes), leads(PAGE, URL, 3));
    }

    #[test]
    fn the_nearest_page_is_the_one_a_link_belongs_to() {
        let nodes = [link(), page(), group(), node("AXWebArea").at(OUTER)];
        assert_eq!(found(&nodes), leads(PAGE, URL, 1));
    }

    #[test]
    fn of_two_links_one_inside_the_other_the_inner_one_counts() {
        let nodes = [link(), node("AXLink").at(OUTER), page()];
        assert_eq!(found(&nodes), leads(PAGE, URL, 2));
    }

    #[test]
    fn a_read_that_fails_anywhere_on_the_way_up_ends_the_search() {
        for broken in 0..3 {
            let mut nodes = [text(), link(), page()];
            nodes[broken] = nodes[broken].unreadable();
            assert_eq!(found(&nodes), None, "node {broken}");
        }
    }

    #[test]
    fn once_it_is_too_late_nothing_more_is_read() {
        for in_time in 0..=3 {
            let asked = Cell::new(0);
            let link = link_around(innermost_first(&[text(), link(), page()]), || {
                asked.set(asked.get() + 1);
                asked.get() > in_time
            });
            assert_eq!(link.is_some(), in_time == 3, "in time for {in_time}");
            assert_eq!(asked.get(), 3.min(in_time + 1), "in time for {in_time}");
        }
    }

    #[test]
    fn a_tree_too_deep_is_given_up_on() {
        let last_in_reach = under(DEEPEST - 2, &[link(), page()]);
        assert_eq!(found(&last_in_reach), leads(PAGE, URL, DEEPEST - 1));
        assert_eq!(found(&under(DEEPEST - 1, &[link(), page()])), None);
        assert!(link_around(going_round(), || false).is_none());
    }

    #[test]
    fn what_holds_other_things_is_a_block() {
        for role in [
            "AXCell",
            "AXGroup",
            "AXList",
            "AXOutline",
            "AXRow",
            "AXScrollArea",
            "AXTable",
            "AXWebArea",
            "AXWindow",
        ] {
            assert!(is_a_block(role), "{role}");
        }
        for role in [
            "AXLink",
            "AXStaticText",
            "AXButton",
            "AXImage",
            "AXTextArea",
            "",
        ] {
            assert!(!is_a_block(role), "{role}");
        }
    }

    fn window() -> Node {
        node("AXWindow").sized(1200.0, 800.0)
    }

    #[test]
    fn a_page_is_the_main_one_when_it_covers_its_window() {
        let cases = [
            ("the whole window", 1200.0, 800.0, true),
            ("under a title bar", 1200.0, 772.0, true),
            ("under as much as may be over it", 1200.0, 740.0, true),
            ("lower than that", 1200.0, 739.0, false),
            ("short by a rounding", 1198.0, 800.0, true),
            ("narrower than a rounding", 1197.0, 800.0, false),
            ("a panel at one side", 400.0, 772.0, false),
        ];
        for (case, width, height, expected) in cases {
            let document = innermost_first(&[page().sized(width, height), group(), window()]);
            assert_eq!(is_main(&document), expected, "{case}");
        }
    }

    #[test]
    fn a_page_held_by_another_with_an_address_is_not_the_main_one() {
        let inside = page().sized(1200.0, 772.0);
        let held = [inside, group(), node("AXWebArea").at(OUTER), window()];
        assert!(!is_main(&innermost_first(&held)));
        let wrapped = [inside, group(), node("AXWebArea"), window()];
        assert!(is_main(&innermost_first(&wrapped)));
    }

    #[test]
    fn a_page_is_not_the_main_one_when_its_window_cannot_be_measured() {
        let inside = page().sized(1200.0, 772.0);
        let cases: [(&str, Vec<Node>); 7] = [
            ("no window", vec![inside, group()]),
            ("a page of no size", vec![page(), window()]),
            ("a window of no size", vec![inside, node("AXWindow")]),
            (
                "a page that cannot be read",
                vec![inside.unreadable(), window()],
            ),
            (
                "a holder that cannot be read",
                vec![inside, group().unreadable(), window()],
            ),
            (
                "a window that cannot be read",
                vec![inside, window().unreadable()],
            ),
            ("a window too far up", {
                let mut nodes = vec![inside];
                nodes.extend(under(DEEPEST, &[window()]));
                nodes
            }),
        ];
        for (case, nodes) in cases {
            assert!(!is_main(&innermost_first(&nodes)), "{case}");
        }
    }

    /// Outermost first: each one holds the ones under it.
    #[derive(Clone)]
    struct Tree {
        node: Node,
        under: Vec<Tree>,
        read: Rc<Cell<usize>>,
    }

    impl Element for Tree {
        fn read(&self) -> Option<Read<Self>> {
            self.read.set(self.read.get() + 1);
            self.node.readable.then(|| Read {
                role: self.node.role.to_owned(),
                classes: Vec::new(),
                holder: None,
            })
        }

        fn within(&self) -> Vec<Self> {
            self.under.clone()
        }

        fn address(&self) -> Option<String> {
            assert_eq!(self.node.role, "AXWebArea", "only a page is asked for it");
            self.node.address.map(str::to_owned)
        }

        fn size(&self) -> Option<Size> {
            self.node.size
        }
    }

    fn tree(node: Node, under: Vec<Tree>) -> Tree {
        Tree {
            node,
            under,
            read: Rc::default(),
        }
    }

    fn filling(address: &'static str) -> Node {
        node("AXWebArea").at(address).sized(1200.0, 772.0)
    }

    fn served_from(window: Tree) -> Option<String> {
        origin_below(window, || false)
    }

    #[test]
    fn an_app_is_served_from_the_first_page_that_fills_its_window() {
        let main = || tree(filling("https://chat.test/a/b?c=d"), Vec::new());
        let panel = || tree(node("AXWebArea").at(OUTER).sized(400.0, 772.0), Vec::new());
        let nameless = tree(node("AXWebArea").sized(1200.0, 772.0), vec![main()]);
        let cases: [(&str, Vec<Tree>); 4] = [
            ("alone", vec![main()]),
            (
                "deep",
                vec![tree(group(), vec![tree(group(), vec![main()])])],
            ),
            ("after a panel", vec![panel(), main()]),
            ("in a page with no address", vec![nameless]),
        ];
        for (case, under) in cases {
            let origin = served_from(tree(window(), under));
            assert_eq!(origin.as_deref(), Some("https://chat.test"), "{case}");
        }
    }

    #[test]
    fn a_page_shown_inside_another_or_beside_it_is_not_the_app() {
        let inside = || tree(filling("https://site.test/"), Vec::new());
        let small = node("AXWebArea").at(PAGE).sized(400.0, 772.0);
        let cases: [(&str, Tree); 6] = [
            ("no page", tree(window(), vec![tree(group(), Vec::new())])),
            ("a panel", tree(window(), vec![tree(small, vec![inside()])])),
            (
                "a page that names nobody",
                tree(window(), vec![tree(filling("about:blank"), vec![inside()])]),
            ),
            (
                "a page of no size",
                tree(window(), vec![tree(page(), Vec::new())]),
            ),
            (
                "a window of no size",
                tree(node("AXWindow"), vec![inside()]),
            ),
            (
                "a page that cannot be read",
                tree(window(), vec![tree(filling(PAGE).unreadable(), Vec::new())]),
            ),
        ];
        for (case, window) in cases {
            assert_eq!(served_from(window), None, "{case}");
        }
    }

    #[test]
    fn an_app_with_too_much_in_its_window_or_too_little_time_is_given_up_on() {
        let read = Rc::new(Cell::new(0));
        let counted = |node: Node| Tree {
            node,
            under: Vec::new(),
            read: Rc::clone(&read),
        };
        let mut under = vec![counted(group()); NEAREST];
        under.push(counted(filling(PAGE)));
        assert_eq!(served_from(tree(window(), under)), None);
        assert!(read.get() <= NEAREST, "{}", read.get());

        let window = tree(window(), vec![tree(filling(PAGE), Vec::new())]);
        assert_eq!(origin_below(window, || true), None);
    }
}
