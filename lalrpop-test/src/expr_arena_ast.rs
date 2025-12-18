use std::cell::RefCell;

#[derive(Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Node<'ast> {
    Value(i32),
    Binary {
        op: Op,
        l: &'ast Node<'ast>,
        r: &'ast Node<'ast>,
    },
    Reduce(Op, List<'ast, Node<'ast>>),
    Paren(&'ast Node<'ast>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum List<'ast, T> {
    Nil,
    Cons(&'ast mut List<'ast, T>, T),
}

impl<'ast, T> List<'ast, T> {
    fn for_each(&self, f: &mut dyn FnMut(&T)) {
        if let List::Cons(ts, t) = self {
            ts.for_each(f);
            f(t);
        }
    }

    fn consume(self, f: &mut dyn FnMut(T)) {
        if let List::Cons(ts, t) = self {
            std::mem::replace(ts, List::Nil).consume(f);
            f(t);
        }
    }
}

pub struct Arena<'ast> {
    data: RefCell<Vec<Vec<Node<'ast>>>>,
}

impl<'ast> Arena<'ast> {
    pub fn new() -> Arena<'ast> {
        Arena {
            data: RefCell::new(vec![]),
        }
    }

    pub fn alloc(&'ast self, n: Node<'ast>) -> &'ast mut Node<'ast> {
        let mut data = self.data.borrow_mut();
        let end_ptr;

        if let Some(vec) = data.last_mut().filter(|v| v.capacity() - v.len() > 0) {
            end_ptr = vec.as_mut_ptr_range().end;
            vec.push(n);
        } else {
            let mut vec = Vec::with_capacity(32);
            end_ptr = vec.as_mut_ptr();
            vec.push(n);
            data.push(vec);
        }

        unsafe { &mut *end_ptr }
    }

    pub fn alloc_slice(&'ast self, list: List<'ast, Node<'ast>>) -> &'ast mut [Node<'ast>] {
        let mut len = 0;
        list.for_each(|_| len += 1);

        let mut data = self.data.borrow_mut();
        let end_ptr;

        if let Some(vec) = data.last_mut().filter(|v| v.capacity() - v.len() >= len) {
            end_ptr = vec.as_mut_ptr_range().end;

            list.consume(|v| vec.push(v));
        } else {
            let mut new_vec = Vec::new();
            new_vec.reserve_exact(len);
            end_ptr = new_vec.as_mut_ptr();

            list.consume(|v| new_vec.push(v));

            if let Some(last) = data.pop() {
                data.push(new_vec);
                data.push(last);
            } else {
                data.push(new_vec);
            }
        }

        unsafe { std::slice::from_raw_parts_mut(end_ptr, len) }
    }
}
