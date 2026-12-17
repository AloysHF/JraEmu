//! IThread (0x01001017) cooperative worker threads.
use super::*;

impl Runtime {
    pub(super) fn thread(&mut self, slot: u32, call: Call) -> Result<u32> {
        let [a, b, c, d] = call.args;
        let m = &mut self.mem;
        match slot {
            0x00 => {
                let n = m.word(a + 4)?.wrapping_add(1);
                m.put(a + 4, n)?;
                Ok(n)
            }
            0x04 => {
                let n = m.word(a + 4)?.wrapping_sub(1);
                if n == 0 {
                    self.threads.retain(|&t| t != a);
                    self.thread_cpus.remove(&a);
                    self.heap.release(m, a, false)?;
                } else {
                    m.put(a + 4, n)?;
                }
                Ok(0)
            }
            0x08 => Ok(0x14),
            0x0c => self.heap.alloc(m, b, false),
            0x10 => self.heap.release(m, b, false),
            0x14 | 0x18 => Ok(1),
            0x1c => {
                log::debug!("thread start {a:x} stack={b:x} fn={c:08x} arg={d:x}");
                m.put(a + 0x10, c)?;
                m.put(a + 0x14, d)?;
                m.put(a + 0x18, 0)?;
                m.put(a + 0xc, 0)?;
                if !self.threads.contains(&a) {
                    self.threads.push(a);
                }
                Ok(0)
            }
            0x20 => {
                log::debug!("thread exit {a:x} ret={b:x}");
                self.thread_exit = Some((a, b));
                Ok(0)
            }
            0x24 => {
                log::debug!("thread join {a:x} cb={b:08x} out={c:x}");
                m.put(a + 0x1c, b)?;
                m.put(a + 0x20, c)?;
                Ok(0)
            }
            0x28 => {
                log::debug!("thread suspend {a:x}");
                self.thread_yield = Some(a);
                Ok(0)
            }
            0x2c => {
                let r = a + 0x40;
                m.put(r + 0x10, RESUME_SENTINEL)?;
                m.put(r + 0x14, a)?;
                Ok(r)
            }
            _ => Err(call.unknown()),
        }
    }

    pub(super) fn run_threads(
        &mut self,
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<()> {
        while let Some(obj) = self.threads.pop() {
            let state = self.mem.word(obj + 0xc)?;
            if state != 0 {
                continue;
            }
            let fn_addr = self.mem.word(obj + 0x10)?;
            let arg = self.mem.word(obj + 0x14)?;
            self.mem.put(obj + 0xc, 1)?;
            let mut cpu = Cpu::default();
            cpu.r[0] = obj;
            cpu.r[1] = arg;
            cpu.r[13] = THREAD_STACK;
            cpu.r[14] = RETURN;
            cpu.bx(fn_addr);
            self.cpu = cpu;
            self.run_thread_loop(obj, fs, screen, budget)?;
        }
        Ok(())
    }

    pub(super) fn resume_thread(
        &mut self,
        obj: u32,
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<()> {
        let Some(cpu) = self.thread_cpus.remove(&obj) else {
            return Ok(());
        };
        self.cpu = cpu;
        self.run_thread_loop(obj, fs, screen, budget)
    }

    fn run_thread_loop(
        &mut self,
        obj: u32,
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<()> {
        loop {
            let pc = self.cpu.r[15];
            if pc == RETURN {
                let ret = self.cpu.r[0];
                return self.finish_thread(obj, ret);
            }
            *budget = budget.checked_sub(1).ok_or(JraError::Budget { pc })?;
            if (0x30000..0x40000).contains(&pc) {
                let value = self.service(fs, screen)?;
                if let Some((o, ret)) = self.thread_exit.take() {
                    return self.finish_thread(o, ret);
                }
                if self.thread_yield.take().is_some() {
                    self.cpu.r[0] = 1;
                    let lr = self.cpu.r[14];
                    self.cpu.bx(lr);
                    let saved = std::mem::take(&mut self.cpu);
                    self.thread_cpus.insert(obj, saved);
                    return Ok(());
                }
                self.cpu.r[0] = value;
                self.cpu.bx(self.cpu.r[14]);
            } else {
                self.cpu.step(&mut self.mem)?;
            }
        }
    }

    fn finish_thread(&mut self, obj: u32, retval: u32) -> Result<()> {
        log::debug!("thread done {obj:x} ret={retval}");
        let m = &mut self.mem;
        m.put(obj + 0x18, retval)?;
        m.put(obj + 0xc, 2)?;
        let join_cb = m.word(obj + 0x1c)?;
        let join_out = m.word(obj + 0x20)?;
        if join_out != 0 {
            m.put(join_out, retval)?;
        }
        if join_cb != 0 {
            log::debug!("thread join callback {join_cb:08x}");
        }
        Ok(())
    }
}
