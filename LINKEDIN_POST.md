I finally got some free time, so naturally I went back to building a terminal emulator in Rust. 😄

I still love low-level systems programming, and QT-shell has been sitting on my list of unfinished projects for a long time. I put it on hold when another big project needed my full attention. Now I’m picking it back up as a side quest.

I’d already laid the foundation when I published nc-parser, a Rust crate that parses the escape sequences terminal programs use to move the cursor, change colors and update the screen.

Coming back to QT-shell meant putting my own crate to work in a native Linux terminal emulator I can actually use.

Here’s what’s working today:

• Tabs with their own layouts, plus horizontal and vertical splits you can keep nesting.

• An independent shell, pseudoterminal (PTY) and 2,000 lines of scrollback in every pane.

• Alt + Arrow keys to jump straight to the pane beside, above or below you.

• 24-bit color, four themes, keyboard zoom and clipboard support on X11 and Wayland.

My favorite part is being able to follow a byte all the way from the shell, through a parser I wrote, to a pixel on the screen. QT-shell renders on the CPU and keeps snapshots of screen rows so it only has to repaint the ones that changed.

One tiny detail taught me a lot: what happens when a program prints the 80th character in an 80-column terminal?

I learned that moving to the next line immediately can leave you with an extra blank line if the program sends a carriage return and a line feed next. The trick is to wait for the next printable character before wrapping.

I also learned how to handle a UTF-8 character arriving across two reads and how to keep the window responsive while several shells are producing output at once.

That’s what I missed about this kind of work. I’ve used a terminal almost every day for years, and now I’m getting to understand the little decisions behind behavior I’ve always taken for granted.

QT-shell is still a work in progress, and it’s open source under the MIT license.

What’s the first program you’d run to put a new terminal emulator through its paces?

QT-shell: https://github.com/DeepArnav1102/rust-terminal

nc-parser: https://crates.io/crates/nc-parser

#RustLang #SystemsProgramming #Linux #OpenSource #BuildInPublic
