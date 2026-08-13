use core::ops::{Deref, DerefMut};

use spin::{Mutex, MutexGuard};

use super::cpu;

pub struct MutexIrq<T>
{
    inner: Mutex<T>,
}

pub struct MutexIrqGuard<'a, T>
{
    guard:       Option<MutexGuard<'a, T>>,
    irq_enabled: bool,
}

impl<T> MutexIrq<T>
{
    /// Wraps a value in an IRQ-aware mutex.
    pub const fn new(value: T) -> Self
    {
        Self {
            inner: Mutex::new(value),
        }
    }

    /// Disables local IRQs, then waits until the mutex is acquired.
    /// The returned guard restores the previous IRQ state on drop.
    pub fn lock(&self) -> MutexIrqGuard<'_, T>
    {
        let irq_enabled = cpu::interrupts_enabled();
        // SAFETY: The guard restores the previous interrupt state on drop.
        unsafe {
            cpu::cli();
        }

        MutexIrqGuard {
            guard: Some(self.inner.lock()),
            irq_enabled,
        }
    }

    /// Disables local IRQs, then tries to acquire the mutex once.
    /// Restores IRQ state immediately if the mutex is already taken.
    pub fn try_lock(&self) -> Option<MutexIrqGuard<'_, T>>
    {
        let irq_enabled = cpu::interrupts_enabled();
        // SAFETY: interrupt state is restored on drop, or below on failure.
        unsafe {
            cpu::cli();
        }

        match self.inner.try_lock() {
            Some(guard) => Some(MutexIrqGuard {
                guard: Some(guard),
                irq_enabled,
            }),
            None => {
                if irq_enabled {
                    // SAFETY: Interrupts were enabled before this try-lock attempt.
                    unsafe {
                        cpu::sti();
                    }
                }
                None
            }
        }
    }
}

impl<T> Deref for MutexIrqGuard<'_, T>
{
    type Target = T;

    fn deref(&self) -> &Self::Target
    {
        self.guard
            .as_ref()
            .expect("MutexIrqGuard must hold a guard until drop")
            .deref()
    }
}

impl<T> DerefMut for MutexIrqGuard<'_, T>
{
    fn deref_mut(&mut self) -> &mut Self::Target
    {
        self.guard
            .as_mut()
            .expect("MutexIrqGuard must hold a guard until drop")
            .deref_mut()
    }
}

impl<T> Drop for MutexIrqGuard<'_, T>
{
    /// Releases the mutex first, then restores the previous IRQ state.
    fn drop(&mut self)
    {
        drop(self.guard.take());

        if self.irq_enabled {
            // SAFETY: Interrupts were enabled before this guard disabled them.
            unsafe {
                cpu::sti();
            }
        }
    }
}
