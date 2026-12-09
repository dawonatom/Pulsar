use crate::*;

impl App {
    pub(crate) fn go(&mut self, r: Route) {
        if r != self.route {
            self.back.push(std::mem::replace(&mut self.route, r));
            self.fwd.clear();
            self.page_ui = Default::default();
            self.pdf = None;
        }
    }

    pub(crate) fn go_back(&mut self) {
        while let Some(r) = self.back.pop() {
            if self.route_valid(&r) {
                self.fwd.push(std::mem::replace(&mut self.route, r));
                return;
            }
        }
    }

    pub(crate) fn go_forward(&mut self) {
        while let Some(r) = self.fwd.pop() {
            if self.route_valid(&r) {
                self.back.push(std::mem::replace(&mut self.route, r));
                return;
            }
        }
    }

    pub(crate) fn route_valid(&self, r: &Route) -> bool {
        match r {
            Route::Note(id) => self.ws.notes.contains_key(id),
            Route::Database(id) => self.ws.databases.contains_key(id),
            Route::Graph => self.ws.settings.exp_graph,
            _ => true,
        }
    }

    pub(crate) fn new_page(&mut self, parent: Option<Id>) {
        let id = self.ws.create_note(parent);
        self.go(Route::Note(id));
        self.ed.pending_focus = None;
    }

    pub(crate) fn new_html(&mut self, parent: Option<Id>) {
        let id = self.ws.create_html_note(parent);
        self.go(Route::Note(id));
        self.ed.pending_focus = None;
    }

    pub(crate) fn new_database(&mut self) {
        let id = self.ws.create_database(tr("main.new_database"));
        self.go(Route::Database(id));
    }

    pub(crate) fn trash(&mut self, id: Id) {
        self.ws.trash_note(id);
        if let Route::Note(cur) = self.route
            && (cur == id || self.ws.is_descendant(cur, id))
        {
            self.route = Route::Dashboard;
        }
    }
}
