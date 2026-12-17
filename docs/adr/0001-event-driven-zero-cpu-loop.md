# Event-Driven 0%-CPU Idle Loop

Rustamic runs as a persistent desktop overlay, so any fixed polling loop or continuous repaint timer would waste CPU/GPU and drain laptop battery. We use a strictly event-driven main loop (`MsgWaitForMultipleObjectsEx` on Windows, native run-loop timers on Linux/macOS) that sleeps indefinitely until an OS message, background worker wakeup, or the single nearest deadline (`next_deadline_us`) fires, and only requests continuous frames when `is_animating()` reports active pixel motion (springs, live EQ, karaoke sweep, marquee, or blinking caret).
