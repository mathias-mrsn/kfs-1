use core::mem::MaybeUninit;

pub(crate) trait Queue<T>
{
    fn push(
        &mut self,
        value: T,
    ) -> bool;

    fn pop(&mut self) -> Option<T>;

    fn is_empty(&self) -> bool;

    fn len(&self) -> usize;
}

pub(crate) struct ArrayQueue<T, const N: usize>
{
    buf:  [MaybeUninit<T>; N],
    head: usize,
    tail: usize,
}

impl<T, const N: usize> ArrayQueue<T, N>
{
    pub(crate) const fn new() -> Self
    {
        Self {
            buf:  [const { MaybeUninit::uninit() }; N],
            head: 0,
            tail: 0,
        }
    }
}

impl<T, const N: usize> Queue<T> for ArrayQueue<T, N>
{
    fn push(
        &mut self,
        value: T,
    ) -> bool
    {
        let next = (self.head + 1) % N;
        if next == self.tail {
            return false;
        }
        self.buf[self.head] = MaybeUninit::new(value);
        self.head = next;
        true
    }

    fn pop(&mut self) -> Option<T>
    {
        if self.head == self.tail {
            return None;
        }
        let value = unsafe { self.buf[self.tail].assume_init_read() };
        self.tail = (self.tail + 1) % N;
        Some(value)
    }

    fn is_empty(&self) -> bool { self.head == self.tail }

    fn len(&self) -> usize
    {
        if self.head >= self.tail {
            self.head - self.tail
        } else {
            N - self.tail + self.head
        }
    }
}

impl<T, const N: usize> Drop for ArrayQueue<T, N>
{
    fn drop(&mut self) { while <Self as Queue<T>>::pop(self).is_some() {} }
}

