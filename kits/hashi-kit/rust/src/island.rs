// Island.ts
#[derive(Clone, Debug)]
pub(crate) struct Component {
    pub members: Vec<usize>,
    pub active: Vec<usize>,
    pub checked: bool,
}
impl Component {
    pub fn new(id: usize) -> Self {
        Self {
            members: vec![id],
            active: vec![id],
            checked: false,
        }
    }
    pub fn inactivate(&mut self, id: usize) {
        if let Some(i) = self.active.iter().position(|&v| v == id) {
            self.active.remove(i);
        } else {
            self.active.pop();
        }
        self.checked = false;
    }
}
