const DEEPEST: usize = 80;
/// A title bar and a row of tools over the page.
const OVER_THE_PAGE: f64 = 60.0;
const ROUNDING: f64 = 2.0;

/// What one thing on the screen is, and what holds it: nothing of what it says.
pub struct Read<E> {
    pub role: String,
    pub holder: Option<E>,
}

#[derive(Clone, Copy)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

pub trait Element: Sized {
    fn read(&self) -> Option<Read<Self>>;
    /// Only for a link and for the page that holds it.
    fn address(&self) -> Option<String>;
    fn size(&self) -> Option<Size>;
}

/// The page a link belongs to, and where the link goes.
pub struct Link<E> {
    pub page: String,
    pub url: String,
    pub document: E,
}

/// The link that holds what was found. Nothing when it is part of a text being written: there a
/// click moves the caret.
pub fn link_around<E: Element>(found: E, too_late: impl Fn() -> bool) -> Option<Link<E>> {
    let mut here = found;
    let mut url = None;
    for _ in 0..DEEPEST {
        if too_late() {
            return None;
        }
        let read = here.read()?;
        match read.role.as_str() {
            "AXLink" if url.is_none() => url = Some(here.address()?),
            "AXTextArea" | "AXTextField" | "AXComboBox" => return None,
            "AXWebArea" => {
                // Without a link below, whose page it is does not matter.
                url.as_ref()?;
                if let Some(page) = here.address() {
                    return url.map(|url| Link {
                        page,
                        url,
                        document: here,
                    });
                }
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

/// Whether what was found is on a page already, whichever it is.
pub fn is_on_a_page<E: Element>(found: E) -> bool {
    let mut here = Some(found);
    for _ in 0..DEEPEST {
        let Some(read) = here.as_ref().and_then(Element::read) else {
            return false;
        };
        if read.role == "AXWebArea" {
            return true;
        }
        here = read.holder;
    }
    false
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
                holder: above.map(|here| Self {
                    here,
                    ..self.clone()
                }),
            })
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

    fn found(nodes: &[Node]) -> Option<(String, String, usize)> {
        link_around(innermost_first(nodes), || false)
            .map(|link| (link.page, link.url, link.document.here))
    }

    fn leads(page: &str, url: &str, document: usize) -> Option<(String, String, usize)> {
        Some((page.to_owned(), url.to_owned(), document))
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
        let cases: [(&str, &[Node], &[usize]); 5] = [
            (
                "a link",
                &[text().at(OUTER), group().at(OUTER), link(), group(), page()],
                &[2, 4],
            ),
            ("a link in another", &[link(), link(), page()], &[0, 2]),
            ("no link", &[text(), group(), page()], &[]),
            ("a text being written", &[text(), written, page()], &[]),
            ("a text inside a link", &[written, link(), page()], &[]),
        ];
        for (case, nodes, expected) in cases {
            let found = innermost_first(nodes);
            let asked = Rc::clone(&found.addresses_asked);
            let _ = link_around(found, || false);
            assert_eq!(*asked.borrow(), expected, "{case}");
        }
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

    #[test]
    fn what_is_on_a_page_is_known_whichever_the_page() {
        let cases: [(&str, Vec<Node>, bool); 6] = [
            ("the page itself", vec![page()], true),
            (
                "a page with no address",
                vec![text(), node("AXWebArea")],
                true,
            ),
            (
                "something deep in a page",
                under(DEEPEST - 1, &[page()]),
                true,
            ),
            ("something too deep", under(DEEPEST, &[page()]), false),
            (
                "a window with no page",
                vec![group(), node("AXWindow")],
                false,
            ),
            (
                "a read that fails",
                vec![text(), group().unreadable(), page()],
                false,
            ),
        ];
        for (case, nodes, expected) in cases {
            assert_eq!(is_on_a_page(innermost_first(&nodes)), expected, "{case}");
        }
        assert!(!is_on_a_page(going_round()));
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
}
