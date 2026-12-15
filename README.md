# Quiz

A small web app for asking students a multiple-choice question during a
lecture, and for collecting their answers.

It has two parts:

* **`quiz-server`** — an HTTP server that shows the question to students,
  collects their answers and serves an API for the CLI. It needs no database:
  it keeps everything in memory, optionally saved to a file to survive a
  restart.
* **`quiz`** — the teacher's command line tool. It reads a question from a
  Markdown file, publishes it on the server, opens the presentation view in a
  browser and, when the teacher closes the question, saves the collected
  answers as a CSV next to the Markdown file.

Everybody authenticates with **OIDC**: students in the browser, the teacher in
the CLI. The web pages are in English or Czech, following the browser's
language; students can switch it on the main page.

*Screenshot of the presentation view on the projector:*

![Screenshot of the presentation view on the projector: the question with
its answers A, B and C, and next to it the QR code and the six-digit code
students join with, the number of answers so far and the Close the question
button.](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/raw/main/misc/screenshot.webp)


## Features

* **Questions in Markdown**, one file each, with syntax-highlighted code,
  images and private teacher notes; see [The question format](#the-question-format).
* **Students join once per lecture** with a QR code or a six-digit code and
  get each new question on their phone automatically; see [Rooms](#rooms).
* **A presentation view** for the projector, with the number of answers
  while the question is open and a bar graph of the results after it closes.
* **Scored answers** with any points, negative ones included, and the
  correct answers revealed when the class is ready.
* **What students see on their phones is
  [configurable](#what-students-see-on-their-phones)**: the question,
  the answers, or both, can be hidden.
* **Time limits**: the server can close a question after a given time.
* **Results in CSV**: the answers to each question, and the points of the
  whole lecture, with points awarded by hand included; see
  [Result files](#result-files). An optional export for [BRUTE](https://brute.fel.cvut.cz).
* **A command line tool** for the teacher, with defaults in
  [configuration files](#configuration-files), shell completions, and
  integration with Midnight Commander and Yazi.
* **Authentication via OpenID Connect** for students and teachers alike.
* **Easy to run**: a single server binary and no database. It keeps
  everything in memory, optionally saved to a file so that no data is lost
  on a restart. Prometheus metrics, a NixOS module, and prebuilt binaries
  for Linux, macOS and Windows.

## Usage

Asking questions with the `quiz` command line tool, for teachers.

### Getting started

1. Install `quiz`: download a [prebuilt binary](https://github.com/wentasah/ctu-quiz/releases) or
   [build it](#building) from source. Optionally set up
   [shell completions](#shell-completions).
2. Tell it which server to use, either with `--server` or once and for all in
   a [configuration file](#configuration-files):
   `server = "https://quiz.iid.ciirc.cvut.cz"` in `quiz.toml`.
3. Write a question in Markdown as described in
   [The question format](#the-question-format) and check it with
   `quiz parse question.md`.
4. Optionally run `quiz login` before the lecture, so that the browser login
   is out of the way.
5. Ask the question with `quiz ask question.md` — see
   [How one question works](#how-one-question-works) for what happens next.
6. Find the answers in the [CSV file](#single-question-answers)
   next to the question, and the points of the whole lecture in the
   [room CSV](#whole-room-lecture-points).
7. Optionally end the lecture with `quiz logout` (or `quiz close`), which
   closes the [room](#rooms). Rooms left open are closed automatically after
   a few hours.

To try everything on one machine without a real identity provider, see
[Trying it out locally](#trying-it-out-locally); to run your own server, see
[Registering the OIDC client](#registering-the-oidc-client),
[Running the server](#running-the-server) and [Deployment](#deployment).

### How one question works

```console
$ quiz ask exercises/01regex/question1.md
Consider the following BASH code: ...

  A) The loop runs in a subshell, so sum stays 0 in the parent shell.
  B) Inside $((...)) the variables need a $, so sum + num is always 0 + 0.
  C) It works only in Bash 4.0 and newer, because older versions lack the $((...)) arithmetic expansion.

Question code:      428173
Students answer at: https://quiz.iid.ciirc.cvut.cz/r/4f3c...c1
Presentation view:  https://quiz.iid.ciirc.cvut.cz/d

The presentation view was opened in a browser.
Press Enter to close the question and save the answers (Ctrl-C or the button in the presentation view work too).
  answers: 17/23
```

The example assumes the server is set in `quiz.toml`; otherwise add
`--server`, as described in step 2 of [Getting started](#getting-started).

The count at the bottom is the number of answers out of the number of
students in the room: those who have its page open, plus those who answered
and left.

1. The CLI parses the Markdown file and shows what it understood, so a broken
   question is noticed before the students see it.
2. It logs the teacher in (once; the token is cached) and publishes the
   question over the API.
3. It opens the **presentation view** in a browser. That page shows
   the question, a QR code with the answer URL, the six-digit question
   code and a live count of the answers. Only the teacher who asked
   the question can see it, so on the first visit the browser may ask
   for the same login as the CLI. If no browser can be opened, the URL
   is printed for opening by hand. The window stays open for the whole
   lecture: every further question appears in it by itself, and a new
   window is only opened when the old one has been closed.
4. Students either scan the QR code or go to the main page, log in and type the
   code — both ways land on the same answer URL. They tap one of the answers and
   may correct it while the question is open.
5. Pressing <kbd>Enter</kbd>, or the *Close the question* button in the presentation view,
   closes the question. Every open browser switches over to a bar graph with
   the results, and the CLI writes
   `question1_2026-09-21_14-05-03.csv` next to `question1.md`.
6. The **next question of the same teacher goes to the same URL**, so the
   students scan or type nothing again: the page they still have open shows
   the new question by itself.

### Teacher CLI

This section describes the teacher's command line tool, `quiz`. Some
examples first:

```sh
quiz ask question.md                # publish, present, collect, save (the main one)
quiz ask question.md -o answers.csv --close-after 120
quiz ask question.md --hide-question   # question only on the projector
quiz ask question.md --labels-only     # phones show A, B, C only
quiz ask question.md --shuffle         # answers in a random order
quiz parse question.md              # check the Markdown, no server needed
quiz login                          # log in ahead of the lecture
quiz whoami                         # who am I, and may I ask questions?
quiz logout [--all]                 # end the lecture: close the room, forget the token
quiz status                         # the room, and the questions the server keeps
quiz status --students              # the students in the room, their answers and points
quiz close <question id>            # if `quiz ask` was interrupted: close and save
quiz close                          # end the lecture but stay logged in: close the room
quiz reveal <question id>           # mark the correct answers, if `quiz ask` did not
quiz award <login> <points> [<id>]  # award points by hand, in a column of their own
```

The output is **colored** when it goes to a terminal. `--color never` (or
`--no-color`) turns the colors off and `--color always` keeps them even in a
pipe; `QUIZ_COLOR` and `color` in a [configuration file](#configuration-files) set the
same. A non-empty `NO_COLOR` environment variable turns the colors off too, as
<https://no-color.org> asks, unless `--color always` says otherwise, and a
non-zero `CLICOLOR_FORCE` keeps them in a pipe. The terminal handling is
that of the [anstream](https://crates.io/crates/anstream) crate.

`--server` (or `QUIZ_SERVER`) selects the server, `--no-browser` never opens a
browser and only prints URLs, `--login-port` sets the port of the local
listener used during the login. The ID token is cached in `tokens.json`
in the [configuration directory](#configuration-files) (mode 0600 on Linux
and macOS), so the browser is normally only needed once a day.

<kbd>Ctrl-C</kbd> does the same as <kbd>Enter</kbd>: the question is closed and the answers are
saved, so a mistyped key does not lose the collected data. So does the
*Close the question* button in the presentation view, for a teacher who stands
at the projector rather than at the keyboard: `quiz ask` notices the
question was closed and saves its answers.

`--close-after` makes the server close the question by itself. The time
counts from when the presentation view first shows the question, so the
time the teacher takes to log in there is not taken from the students;
with `--no-browser`, when the CLI cannot tell whether the view will be
opened at all, it counts from when the question is asked. The button
empties from right to left like a progress bar, so the class sees how much
time is left.
<kbd>Space</kbd> in `quiz ask` pauses the countdown, for instance to
explain something, and resumes it with the time that was left; the bar on
the projector stands still and fades meanwhile. A server restart keeps the
countdown as it was.

When every student in the room has answered, `quiz ask` rings the terminal
bell, so the teacher notices without watching the count; `--no-bell` (or
`no-bell = true` in a [configuration file](#configuration-files)) keeps it
quiet.

In a terminal, `quiz ask` clears the screen before it shows the question,
so that only the current question is on it; `--no-clear` (or
`no-clear = true`) keeps what was there.

Once a scored question is closed, `quiz ask` waits for one more
<kbd>Enter</kbd> before the correct answers are marked in the results, so
that the class can talk about the bar graph first.
The *Show the correct answers* button in the presentation view reveals them
too, and `quiz ask` then ends by itself. <kbd>Ctrl-C</kbd>, or a standard input that is
not a terminal, ends `quiz ask` without revealing them; `quiz reveal
<question id>` or the button does it later. An open question cannot be
revealed.

#### Configuration files

Default values of the options can be kept in TOML files, so that they need
not be typed every time. `quiz` reads two of them, and skips those that do
not exist:

* `config.toml` in the configuration directory, for the teacher's own
  defaults. The configuration directory is `$XDG_CONFIG_HOME/quiz` (by
  default `~/.config/quiz`) on Linux and macOS, and `%APPDATA%\quiz` on
  Windows. `quiz` keeps its cached login token there too.
* `quiz.toml` in the current directory or the nearest of its parents, for
  the defaults of one course, kept next to its questions.

`quiz.toml` wins over `config.toml`, so a course directory can override the
teacher's own defaults. The keys are the long option names, with the options
of a subcommand in a table of its name:

```toml
server = "https://quiz.iid.ciirc.cvut.cz"
# brute = true  # Write room points also as a zip that BRUTE (https://brute.fel.cvut.cz) can import

[ask]
shuffle = true
hide-question = true
close-after = 120 # seconds
room-dir = true    # save results to one directory per lecture

[award]
room-dir = true    # the same directory as `quiz ask`
```

An unknown key or subcommand is an error that names the file, so a typo
does not go unnoticed.

A question file may set options of `quiz ask` for itself, as TOML **front
matter** between two `+++` lines at its very top. The keys are the long
option names of `ask`, without the `[ask]` table:

```markdown
+++
shuffle = true
close-after = 60
+++

Which color of light has the longest wavelength?
```

From the weakest to the strongest, the defaults come from `config.toml`,
`quiz.toml`, and the front matter; an environment variable or an option on
the command line wins over all of them. A flag set to `true` in a file or
in the front matter cannot be switched off on the command line, only by
`false` in a place that wins over it. The `--help` output shows the
defaults in effect for the options that take a value. `quiz parse` checks
the front matter and prints it; it is never sent to the server.
[`testsupport/front-matter.md`](testsupport/front-matter.md) is an example.

### Result files

`quiz` saves the results in CSV files: the answers to each question, and a
summary of the points from all questions in the room (lecture).

#### Single question answers

The answers of every question are stored in a CSV file with one row
per student, sorted by login:

```csv
login,name,points,answer,answer_text,answered_at,seconds
novakja1,Jan Novák,0.0,B,"Inside $((...)) the variables need a $, so sum + num is always 0 + 0.",2026-09-21T12:05:41.881Z,18.4
svobodpe,Petra Svobodová,-1.0,C,"It works only in Bash 4.0 and newer, because older versions lack the $((...)) arithmetic expansion.",2026-09-21T12:05:44.102Z,20.6
```

`points` holds the points of the chosen answer; a question without points
has no such column. `seconds` is how long after the question was asked the
student answered, to a tenth of a second.

The file name is the base name of the question file plus the date and time:
`question.md` → `question_2026-09-21_14-05-03.csv`, written into the same
directory unless `--output` says otherwise. `quiz ask --output-dir DIR`
writes it into `DIR` instead, together with the CSV with the points of the
room described below; the directory is created when it does not exist.
With `--room-dir`, both files go to a directory named like the CSV of the
room, e.g. `room_2026-09-21_14-00-07_428173/`, created next to the question
file or in the `--output-dir`, so that all questions of one lecture end up
together.

#### Whole room (lecture) points

Besides the answers of the question, every scored question closed by `quiz
ask` or `quiz close <id>` updates a CSV with the points of the whole
[room](#rooms): one row per student, sorted by login, one column per scored
question in the order they were asked, headed by its file name, and the
total in the last column:

```csv
login,name,question1.md,question2.md,total
novakja1,Jan Novák,1.0,-0.5,0.5
svobodpe,Petra Svobodová,1.0,,1.0
```

An empty cell means the student did not answer that question; it counts as
nothing towards the total. A file asked twice gets a second column headed
`question1.md (2)`. Questions without points are left out.

The file is named after the date and time the room was opened and the room
code, `room_2026-09-21_14-00-07_428173.csv`, and written next to the
question file, so all questions of one lecture end up in the same file as
long as they live in one directory. It is written anew each time from the
questions the server still keeps in the room, so a question dropped from the
room (see below) drops out of the file as well.

Next to it, and rewritten along with it, the OpenDocument spreadsheet
`room_2026-09-21_14-00-07_428173.ods` (for LibreOffice Calc and similar
applications) has two sheets, both with the same students and questions as
the CSV:

* *Points*: the points for each question, and a total computed with a
  `SUM` formula and shown as a data bar. Each question has its own
  color scale, from red for the points of its worst answer to green
  for its best one. Points given by hand range from red at 0 to green
  at the highest number given.
* *Time*: the seconds each student took to answer, counted from when the
  question was asked. Each question has its own color scale, from green
  at 0 seconds to red at its `--close-after` limit, or, without a limit,
  from its fastest answer to its slowest. Columns of points given by hand
  stay empty.

  The `--close-after` countdown starts only when the presentation view
  first shows the question, so a student can take slightly longer than
  the limit. Such a cell is fully red.

These color scales need a server newer than 0.3.0. With an older server,
each question's scale runs from its lowest points to its highest, and
from its fastest answer to its slowest.

The question file names in the header are rotated by 90°, so that the
columns stay narrow. The colors and data bars are a LibreOffice extension
of the format, which other applications may ignore. The spreadsheet needs
the `ods` feature of the CLI, which is on by default.

With `--brute` (or `QUIZ_BRUTE=true`, or `brute = true` in a
[configuration file](#configuration-files)), the points of the room are also
written in the format [BRUTE](https://brute.fel.cvut.cz) imports: next to
the CSV above, a CSV without a header with just the login and the total,
zipped into `room_2026-09-21_14-00-07_428173.brute.zip`:

```csv
novakja1,0.5
svobodpe,1.0
```

This needs the `brute` feature of the CLI, which is on by default; a CLI
built with `--no-default-features` has no `--brute` option and rejects
`brute` in a configuration file.

### Rooms

Every teacher has a *room* with one QR code (the URL `/r/<token>`) and one
six-digit code. Every question the teacher asks appears in it, so students
join once per lecture. The room closes when the teacher runs `quiz logout`
or `quiz close`, or by itself when no question has been asked for
`--question-ttl-hours` (4 by default). A restart of the server closes it
too, unless the server runs with `--state-file` (see
[Deployment](#deployment)). A lecture therefore goes like this:

* The first `quiz ask` opens the room. Students scan the QR code or type the
  code once and keep that page open.
* Each further `quiz ask` by the same teacher puts a new question into the
  same room. The students' pages learn about it over the event stream and
  render it on their own; latecomers can still use the QR code or the code,
  since neither has changed.
* Between questions, the page shows the results of the previous question
  until the next one arrives.
* A question that is still open when the next one is asked stays open for its
  own `quiz ask` — pressing <kbd>Enter</kbd> there still closes it and writes its CSV —
  but the students have already moved on to the new one.
* A room keeps at most 100 questions. Asking another one drops the oldest,
  together with its answers. Only the question being asked keeps its text
  and possible answers; once the next one is asked, the earlier one keeps
  only who answered with which label and for how many points, which is
  enough for the points of the room but no longer for its detailed results.
* A question may take at most 10 MiB of the server's memory, counting its
  Markdown and the HTML rendered from it, images included; a bigger one is
  refused with an explanation.
* `quiz status` shows the room — its code, URLs, how many students have it
  open — and every question still kept in it, with its id, state, number of
  answers and how long until the server drops it. That is where to find the
  id for `quiz close <id>` after an interrupted `quiz ask`. With
  `--students` it lists, instead, every student who is in the room or
  answered a question kept in it, whether they have it open now, how many of
  the kept questions they answered and their points; `--format json`,
  `jsonl` or `csv` prints the same for scripts instead of the table.
* `quiz award <login> <points> [<id>]` awards a student points by hand, for
  something done outside the quiz. They go into the room CSV in a column
  named by the id, `manual` without one, and count towards the total.
  A real question is never changed: when the id is the file name of one, or
  the student has points under it already, the points go under `<id>#2`,
  `<id>#3`, ... instead. The room CSV is rewritten right away, in the
  current directory, or where `--output-dir` and `--room-dir` say, as with
  `quiz ask`. When `quiz ask` saves into the room directory, set
  `room-dir = true` under `[award]` in `quiz.toml` too (see the
  [example](#configuration-files)), so that the points end up in the same room CSV.

  [`scripts/award.sh`](scripts/award.sh) saves typing the login: it lets you pick the student
  from `quiz status --students` with [fzf](https://github.com/junegunn/fzf)
  (and [jq](https://jqlang.org)), then passes the rest of its arguments to
  `quiz award`. Nothing is awarded when fzf is left with <kbd>Esc</kbd>. Sourced
  without arguments, it defines the shell function `award` instead:

  ```sh
  scripts/award.sh 1    # pick a student, award 1 point
  . scripts/award.sh    # e.g. in ~/.bashrc; then: award 0.5
  ```
* **`quiz close` without a question id closes the room**: its questions are
  dropped, the students' pages reload and report that the room is gone, and
  the URL and the code stop working. The next question opens a new room with
  a new code. This ends a lecture deliberately instead of waiting until the
  room closes by itself after `--question-ttl-hours`, and the teacher stays
  logged in.
* **`quiz logout` does the same and also forgets the token**, which is the
  way to end a lecture for good on a shared machine.
* Each answer carries the id of the question that was on the student's
  screen, so an answer sent just as the teacher moves on is dropped instead
  of being counted for the wrong question.

The presentation view (`/d`) shows the room of the teacher logged in in
the browser, always with its current question. Its URL is the same for
everybody; anybody without a room gets a page saying so. The server keeps
an event stream to each open presentation view, so it knows whether one
exists, and `quiz ask` opens a browser only when none does.

Two lectures held at the same time under the same login would share a room;
use a second login (or log out in between) to keep them apart.

### What students see on their phones

Everything students need is on the projector, so their own screen does not
have to repeat it — and what is not on their screen is a lot more work to
paste into a chatbot:

| `quiz ask`        | On the phone                                                                  |
|-------------------|-------------------------------------------------------------------------------|
| (nothing)         | the question and the answers                                                  |
| `--hide-question` | the answers only; *"The question is on the screen only."* instead of the text |
| `--hide-answers`  | the question with bare labels `A`, `B`, `C`, … to choose from                 |
| `--labels-only`   | a keypad of the labels `A`, `B`, `C`, …                                       |
| `--shuffle`       | the answers in a random order, the same one as on the projector               |

`--labels-only` is the short way of writing `--hide-question --hide-answers`.
`--shuffle` combines with any of them; see [below](#shuffling-the-answers).

`quiz ask` prints what it settled on (`Students see:
…`), the choice is in the log next to the created question, and it holds for
the results of that question as well — the bar graph on a phone then shows
the counts without the answer texts. The presentation view, the CSV and the
API always carry the full text.

Whatever they see, a badge at the top of the phone screen says whether the
question is *scored* (its answers carry points) or *not scored*, so students
know whether it counts. Which answer earns the points stays hidden until the
teacher reveals it. The presentation view does not show the badge.

### Shuffling the answers

`quiz ask --shuffle` puts the possible answers in a random order before the
question is published. The labels are handed out afterwards, so `A` is still
the first answer on the screen and everybody sees that one order: the
projector, every phone and the CSV. Asking the same file again shuffles
anew, so the correct answer is not where it was last year, and the CLI prints
the order it ended up with.

### The question format

A question is one Markdown file. Everything above the first horizontal rule
(`---`) is the question; the top-level list items below it are the possible
answers. [`testsupport/question.md`](testsupport/question.md) is a working
example, and the one the tests use:

````markdown
Consider the following BASH code:

``` bash
sum=0
cat numbers.txt | while read -r num; do
    sum=$((sum + num))
done
echo "Total: $sum"
```

What's wrong with it?

---

- [x] The loop runs in a subshell, so `sum` stays 0 in the parent shell.

- [ ] Inside `$((...))` the variables need a `$`, so `sum + num` is always
  0 + 0.

- [ ] It works only in Bash 4.0 and newer, because older versions lack the
  `$((...))` arithmetic expansion. {-1}
````

Details worth knowing:

* Answers are labeled `A`, `B`, `C`, … in the order they appear, and there may
  be at most 26 of them. At least two are required.
* An answer may span several lines and contain any inline Markdown; nested
  lists stay part of the answer they belong to.
* `---`, `***` and `___` all work as the separator, and a rule inside a fenced
  code block is ignored.
* If the file starts with a heading, it becomes the page title.
* Anything after the answers is **teacher notes**: the answers end with the
  first top-level element below the `---` rule that is not a list item (a
  paragraph, a heading, another `---`, …). `quiz parse` and `quiz ask` print
  the notes in the terminal, but `quiz ask` does not send them to the
  server, so students never see them:

  ```markdown
  Which color of light has the longest wavelength?
  ---
  - [x] Red
  - [ ] Green
  - [ ] Blue
  Red ≈ 620–750 nm, green ≈ 495–570 nm, blue ≈ 450–495 nm.
  ```
  The last line is the teacher notes;
  [`testsupport/teacher-notes.md`](testsupport/teacher-notes.md) is a longer
  example.
* Answers may be **scored**. `- [x] …` is a correct answer worth 1 point and
  `- [ ] …` a wrong one worth 0; `{2}`, `{0.5}` or `{-1}` at the very end of
  an answer sets its points explicitly, with or without a checkbox:

  ```markdown
  - [x] The loop runs in a subshell, so `sum` stays 0 in the parent shell.
  - [ ] Inside `$((...))` the variables need a `$`.
  - [ ] It works only in Bash 4.0 and newer. {-1}
  ```

  Either every answer is marked or none is, so a forgotten mark is an error
  rather than a silent zero. The marks are removed from what students see;
  once the question is closed and the teacher presses <kbd>Enter</kbd> once more, the
  results mark the answers worth points with a ✓, on the projector and the
  phones alike. `quiz parse` and `quiz ask`
  print the points of each answer, the summary adds the average, and the CSV
  gets a `points` column. Braces count only as the last word of an answer
  and only around a plain number, so `a{2}` in a regular expression stays
  part of the text.

  [`testsupport/unscored.md`](testsupport/unscored.md) is an example
  of an unscored question without any points.
* Fenced code blocks are **syntax highlighted**, in the question and in the
  answers alike, from the language of the fence (```` ``` bash ````). The
  highlighter is [syntect](https://crates.io/crates/syntect) with the Sublime
  syntax definitions compiled into the server, so it needs no network and no
  JavaScript: bash, C, C++, Rust, Python, Make, asm, diff, JSON, YAML, SQL and
  about a hundred more work out of the box. An unknown or missing language
  just means unhighlighted code.
* The question and the answers may show **images**, written the Markdown way:

  ```markdown
  ![Venn diagram](img/diagram.svg)
  ```

  The path is relative to the question file. `quiz` sends the image files
  along with the question and the server puts them into the page as `data:`
  URLs, so they need no web server of their own; PNG, JPEG, GIF, WebP, AVIF
  and SVG are supported. An image given by an `https://` URL is left for the
  browsers to fetch. In the terminal and the CSV an image is its
  description, or its file name when the description is empty, so that an
  answer that is just `- ![](img/circle-blue.svg)` still reads as
  `circle-blue.svg`. [`testsupport/images.md`](testsupport/images.md) is an
  example.
* `quiz parse question.md` shows how a file is parsed without contacting the
  server.
* HTML written in the Markdown is **escaped**, not rendered: the question is
  shown to a whole lecture hall, so `<script>` in it must not run in their
  browsers. For the same reason, links and images may only use `http`,
  `https` or `mailto` URLs, or relative ones; a `javascript:` link is left
  as plain text.
* A question file may be made **executable** and given a shebang line, so that
  asking the question is a matter of running the file:

  ```markdown
  #!/usr/bin/env -S quiz ask
  ```

  The shebang belongs to the script, not to the question, so `quiz` drops it.
  Front matter, if any, goes right after it.
  This happens only for a file that really is executable: in an ordinary
  Markdown file a first line starting with `#!` stays part of the question.
  [`testsupport/executable.md`](testsupport/executable.md) is the example
  question in this form.

### Integration with other tools

#### Shell completions

They are generated while the CLI is compiled, from the very command line the
binary parses, so they never fall behind the options. `cli/build.rs` writes
one script per shell (bash, zsh, fish, elvish, PowerShell) into
`target/<profile>/build/ctu-quiz-*/out/completions/`, and into
`$QUIZ_COMPLETIONS_DIR` as well when that variable is set:

```sh
QUIZ_COMPLETIONS_DIR=$PWD/completions cargo build --release
source completions/quiz.bash                       # this shell, right now
install -Dm644 completions/_quiz ~/.local/share/zsh/site-functions/_quiz
```

`nix build` installs the bash, zsh and fish scripts into the package itself,
so `nix profile install` or the NixOS module brings completion along.

#### Midnight Commander

[`misc/mc.menu`](misc/mc.menu) is a user menu for
[Midnight Commander](https://midnight-commander.org) that asks the question
under the cursor with <kbd>F2</kbd> <kbd>q</kbd>, or checks it with
<kbd>F2</kbd> <kbd>p</kbd>. Copy it into the
directory with the questions as `.mc.menu`; mc uses it only there, and only
when it is owned by you or root and is not world-writable:

```sh
install -m644 misc/mc.menu ~/courses/os/questions/.mc.menu
```

#### Yazi

In the [Yazi](https://yazi-rs.github.io) file manager, <kbd>Enter</kbd> on a
question file asks the question, and <kbd>O</kbd> (open with) offers to check
or edit it as well, once you add this to `~/.config/yazi/yazi.toml`:

```toml
[opener]
quiz = [
  { run = "quiz ask %s1", block = true, desc = "Ask the question" },
  { run = "quiz parse %s1 | less -R", block = true, desc = "Check the question" },
]

[open]
prepend_rules = [
  { url = "**/quiz/**/*.md", use = ["quiz", "edit"] },
]
```

The rule applies to Markdown files anywhere below a directory named `quiz`,
such as `os/quiz/question.md` or `os/quiz/week1/question.md`. The pattern is
matched against the whole path, and once it contains a `/`, `*` does not
cross directories, hence the `**`. `**/*quiz*.md` would match files with
`quiz` in their name instead. `block = true` hands the
terminal over to `quiz` until it ends, so that <kbd>Enter</kbd> reaches
`quiz ask`.

### Building

```sh
cargo build --release          # target/release/quiz-server, target/release/quiz
cargo test                     # unit tests plus end-to-end tests
```

Built and tested with Rust 1.99; at least 1.88 is needed. No C libraries
are needed: TLS is provided by rustls, and the stylesheet, the script and
the HTML templates are compiled into the binaries.

With Nix: `nix build` builds both binaries, `nix develop` gives a shell with
the toolchain.

Syntax highlighting sits behind the `highlight` feature of `ctu-quiz-common`,
which `quiz-server` turns on: only the server renders HTML. Building the CLI
on its own (`cargo build -p ctu-quiz`) therefore leaves the syntax
definitions out.

The CLI is also published on [crates.io](https://crates.io/crates/ctu-quiz),
so it can be installed without cloning the repository. Use one of these
commands:

```sh
cargo install --locked ctu-quiz  # the latest release, compiled from source
cargo binstall ctu-quiz          # the latest release, prebuilt
cargo install --locked --git https://gitlab.fel.cvut.cz/sojkam1/quiz.git ctu-quiz  # main
```

`--locked` builds with exactly the versions of the dependencies the release
was tested with; without it, Cargo picks their newest versions, which may
not build. [`cargo binstall`](https://github.com/cargo-bins/cargo-binstall),
which has to be installed first, downloads the
[prebuilt binaries](#prebuilt-binaries) of the release and compiles only on
platforms that have none. All three commands put `quiz` into
`~/.cargo/bin`.

To compile, Cargo 1.88 or newer is needed (check with `cargo --version`).
On Debian or Ubuntu, `sudo apt install cargo` installs it; if the
distribution's version is too old, install the toolchain with
[rustup](https://rustup.rs) instead.

#### Prebuilt binaries

Download the binaries of a released version, or of the development
version:

* **Released versions**, which are kept for good, on the
  [GitLab releases page](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/releases)
  and on the [GitHub releases page](https://github.com/wentasah/ctu-quiz/releases).
* **The development version**, the newest build of the `main` branch:

  | Platform | Binaries | Download |
  |---|---|---|
  | Linux x86-64, glibc 2.28+ | `quiz`, `quiz-server` | [build-linux-gnu](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/jobs/artifacts/main/download?job=build-linux-gnu) |
  | Linux x86-64, static (musl) | `quiz`, `quiz-server` | [build-linux-musl](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/jobs/artifacts/main/download?job=build-linux-musl) |
  | Linux ARM64, glibc 2.28+ | `quiz`, `quiz-server` | [build-linux-aarch64-gnu](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/jobs/artifacts/main/download?job=build-linux-aarch64-gnu) |
  | Linux ARM64, static (musl) | `quiz`, `quiz-server` | [build-linux-aarch64-musl](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/jobs/artifacts/main/download?job=build-linux-aarch64-musl) |
  | macOS, Apple Silicon and Intel | `quiz` | [build-macos](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/jobs/artifacts/main/download?job=build-macos) |
  | Windows x86-64 | `quiz.exe` | [build-windows](https://gitlab.fel.cvut.cz/sojkam1/quiz/-/jobs/artifacts/main/download?job=build-windows) |

  The GitLab CI (`.gitlab-ci.yml`) cross-compiles these on every push, and
  in the weekly pipeline that checks for security updates, with
  [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild).

The macOS binary is not signed, so Gatekeeper refuses to start it when it was
downloaded with a browser; `xattr -d com.apple.quarantine quiz` lets it run.

## Administration

Running `quiz-server`, locally or in production.

### Trying it out locally

The repository contains a **development identity provider** so that the whole
app can be tried out on one machine, with no credentials and nothing to
register. It speaks real OpenID Connect but asks for no password: you type a
login into a form and get a token for it. Never run it anywhere but on your own
machine.

Three terminals, from the directory of this README:

```sh
# 1. the development identity provider (http://127.0.0.1:9000)
cargo run -p quiz-testsupport --bin mock-idp

# 2. the quiz server (http://localhost:8080)
cargo run -p quiz-server -- \
    --oidc-issuer http://127.0.0.1:9000 \
    --oidc-client-id quiz \
    --teachers sojkam1

# 3. ask the example question
cargo run -p ctu-quiz --bin quiz -- ask testsupport/question.md
```

What happens then:

1. The CLI prints the parsed question and opens a browser for the login. The
   development provider asks *who are you?* — log in as `sojkam1`, the login
   passed to `--teachers`.
2. The CLI publishes the question and opens the presentation view: the
   question, a QR code, the six-digit code and a live counter. The browser
   usually still has the session from step 1; if not, log in as `sojkam1`
   again. Add `--no-browser` if you would rather open the printed URLs
   yourself.
3. To act as a student, open <http://localhost:8080/> **in a private window**
   (so it gets a session of its own), log in as somebody else, for example
   `novakja1`, type the code and pick an answer. The counter in the
   presentation view and in terminal 3 goes up immediately. Repeat in further
   private windows for more students.
4. Press <kbd>Enter</kbd> in terminal 3. The question closes, every open page switches to
   the bar graph, and `question_<date>_<time>.csv` appears next to the
   Markdown file.

Worth knowing:

* Use `http://localhost:8080` consistently. The session cookie belongs to the
  host name it was issued for, so mixing `localhost` and `127.0.0.1` means
  logging in twice.
* `quiz logout` closes the room and forgets the cached teacher token, which
  is how you end a lecture and how you log in as somebody else on the next
  `quiz ask`.
* The server logs everything to `quiz-server.log` in the current directory, so
  `tail -f quiz-server.log` is a good fourth terminal.
* To scan the QR code with a phone, everything has to be reachable from the
  phone, so use the address of your machine on the network instead of
  localhost:

  ```sh
  cargo run -p quiz-testsupport --bin mock-idp -- --listen 192.168.1.5:9000
  cargo run -p quiz-server -- --listen 0.0.0.0:8080 \
      --public-url http://192.168.1.5:8080 \
      --oidc-issuer http://192.168.1.5:9000 \
      --oidc-client-id quiz --teachers sojkam1
  ```

To try the same walk-through against a real identity provider instead, run for
example Keycloak in development mode, create a client as described in the next
section, and point `--oidc-issuer` at
`http://localhost:8081/realms/<your realm>`.

### Registering the OIDC client

The server needs one OIDC client at your identity provider (Keycloak, the CTU
SSO, …):

| Setting | Value |
| --- | --- |
| Client ID | e.g. `quiz`, passed as `--oidc-client-id` |
| Redirect URI | `<public URL>/auth/callback` |
| Grant type | authorization code, with PKCE |
| Scopes | `openid profile email` |
| Client secret | optional; leave unset for a public client |

The CLI can reuse the same client (it is then used as a public client with a
loopback redirect URI) or get one of its own via `--oidc-cli-client-id`. Its
redirect URI is `http://127.0.0.1:<port>/callback`. The CLI calls the API with
the access token it gets, and the server only accepts access tokens whose
audience (`aud`) contains the server's client ID, so tokens issued to the CLI
client have to carry it; in Keycloak, add an audience mapper for the server's
client to the CLI's client. `--oidc-audiences` names further audiences that
the server accepts as well. Providers that follow
RFC 8252 accept any loopback port; for stricter ones, register
`http://127.0.0.1:28191/callback` and set `--oidc-cli-redirect-uri`. The CLI
asks the server which client to use, so teachers only ever configure
`--server`.

The login name of a user is taken from the `preferred_username` claim, which is
the familiar eight-character login (`sojkam1`) at CTU. Use `--login-claim
email` or `--login-claim subject` if your provider is different.

Who may ask questions is given by `--teachers`, a list of logins, and by
`--teacher-roles`, a list of roles: anybody whose access token lists one of
them in the `roles` claim (a string or an array of strings; `--roles-claim`
names another claim) is a teacher too. Either list suffices. The roles are
read from the access token the CLI presents, so the claim has to be added to
the tokens of the CLI's client. At CTU, the `13133-osy-quiz-cli` client puts
`teacher` into `roles` for employees, so

```sh
quiz-server ... --teacher-roles teacher
```

lets every employee ask questions.

### Running the server

```sh
quiz-server \
    --listen 127.0.0.1:8080 \
    --public-url https://quiz.iid.ciirc.cvut.cz \
    --oidc-issuer https://idp.example.org/realms/fel \
    --oidc-client-id quiz \
    --teachers sojkam1,stepan
```

Every option has an environment variable, which is what the systemd unit and
the container image use (`quiz-server --help` lists them all):

| Option | Variable | Default |
| --- | --- | --- |
| `--listen` | `QUIZ_LISTEN` | `127.0.0.1:8080` |
| `--public-url` | `QUIZ_PUBLIC_URL` | `http://localhost:8080` |
| `--log-file` | `QUIZ_LOG_FILE` | `quiz-server.log` |
| `--log-filter` | `QUIZ_LOG_FILTER` | `info` (`RUST_LOG` wins) |
| `--oidc-issuer` | `QUIZ_OIDC_ISSUER` | required |
| `--oidc-client-id` | `QUIZ_OIDC_CLIENT_ID` | required |
| `--oidc-client-secret` | `QUIZ_OIDC_CLIENT_SECRET` | none (public client) |
| `--oidc-cli-client-id` | `QUIZ_OIDC_CLI_CLIENT_ID` | same as the server's |
| `--oidc-cli-redirect-uri` | `QUIZ_OIDC_CLI_REDIRECT_URI` | any loopback port |
| `--oidc-scopes` | `QUIZ_OIDC_SCOPES` | `openid,profile,email` |
| `--oidc-audiences` | `QUIZ_OIDC_AUDIENCES` | none |
| `--teachers` | `QUIZ_TEACHERS` | required, unless `--teacher-roles` or `--allow-any-teacher` |
| `--teacher-roles` | `QUIZ_TEACHER_ROLES` | none |
| `--roles-claim` | `QUIZ_ROLES_CLAIM` | `roles` |
| `--allow-any-teacher` | `QUIZ_ALLOW_ANY_TEACHER` | off |
| `--login-claim` | `QUIZ_LOGIN_CLAIM` | `preferred-username` |
| `--question-ttl-hours` | `QUIZ_QUESTION_TTL_HOURS` | `4` |
| `--session-ttl-hours` | `QUIZ_SESSION_TTL_HOURS` | `12` |
| `--state-file` | `QUIZ_STATE_FILE` | none (state in memory only) |
| `--trust-proxy` | `QUIZ_TRUST_PROXY` | off |
| `--default-lang` | `QUIZ_DEFAULT_LANG` | `en`; `cs` is the other choice |

`--public-url` may contain a path prefix (`https://osy.fel.cvut.cz/quiz`); the
server then serves all its pages under that prefix, so the reverse proxy has to
forward the path unchanged — see `deploy/nginx.conf.example`.

### Deployment

The server speaks plain HTTP and expects a reverse proxy in front of it for
TLS. Ready-made pieces:

* `deploy/nginx.conf.example` — TLS, forwarded headers and the unbuffered
  proxying that the event streams need.
* `deploy/quiz-server.service` and `deploy/quiz-server.env.example` — a
  hardened systemd unit using `DynamicUser`, with the log in
  `/var/log/quiz-server`.
* `Dockerfile` and `docker-compose.yml` — a two-stage build producing an image
  with both binaries.
* `flake.nix` — `nix build`, `nix develop`, and a NixOS module; the package
  and the module themselves are in `nix/package.nix` and `nix/module.nix`:

  ```nix
  {
    imports = [ inputs.quiz.nixosModules.default ];
    services.quiz-server = {
      enable = true;
      publicUrl = "https://quiz.iid.ciirc.cvut.cz";
      issuer = "https://idp.example.org/realms/fel";
      teachers = [ "sojkam1" ];
      environmentFile = "/run/secrets/quiz-server.env";  # the client secret
    };
  }
  ```

By default nothing is stored on disk, so a restart loses all rooms,
questions and answers: students need the code of a new room, and browser
sessions have to log in again (the cookie signing key is new). The CSV files
that `quiz` has already written are not affected.

To restart the server, e.g. for an update, in the middle of a lecture without losing
anything, give it `--state-file` (`QUIZ_STATE_FILE`). On SIGTERM or SIGINT the
server then writes the rooms, questions and answers to that file, and reads
them back the next time it starts, dropping what has outlived
`--question-ttl-hours` in the meantime. Students keep their room URL and code
and only have to log in again, as sessions are not saved. A state file that
cannot be read is only warned about in the log, and the server starts from
scratch, overwriting the file when it stops next time. The
systemd unit in `deploy/` has the lines for this commented out, and the NixOS
module has `services.quiz-server.saveState`. This departs from
[requirement 4](#where-each-requirement-is-implemented), so it is off by
default.

### Changing the colors

The highlighter emits one CSS class per Sublime scope (`hl-keyword`,
`hl-string`, `hl-comment`, …) instead of inline colors, so the palette lives
in `server/static/app.css` in the `--hl-*` variables, once for the light theme
and once for the dark one. Only leaf scopes are colored there: scopes such as
`meta` or `function` wrap whole regions, and coloring them would tint entire
function bodies.

### Adding a language

The texts of the web pages are [Fluent](https://projectfluent.org/) messages
in `server/locales`, one file per language. To add one, translate
`server/locales/en.ftl` into a file named after the language's tag, say
`de.ftl`, and add a line for it to the `languages!` list in
`server/src/i18n.rs`:

```rust
languages! {
    En = "en", "English";
    Cs = "cs", "Čeština";
    De = "de", "Deutsch";
}
```

The language selector on the main page then offers it, browsers asking for it
get it, and `--default-lang de` makes it the default. `cargo test` fails while
the new file lacks a message of `en.ftl` or has one more.

### Logging

All operations go to the log file **and** to the standard error output: logins,
created questions (with code and URLs), every recorded answer, closing a
question, exported results, refused tokens and one line per HTTP request.

```
2026-09-21T12:04:58.402Z  INFO http{method=POST uri=/api/v1/questions}: quiz_server::api:
    question created question=4f3c…c1 code=428173 teacher=sojkam1 source=question.md answers=3
2026-09-21T12:05:41.881Z  INFO http{method=POST uri=/r/7b21…9f/answer}: quiz_server::web:
    answer recorded question=4f3c…c1 login=novakja1 answer=B changed=false total=12
```

Use `--log-filter` or `RUST_LOG` (e.g. `RUST_LOG=info,quiz_server=debug`) to
change the verbosity. The log is append-only and never read back by the server.

### Metrics

`GET /metrics` serves Prometheus metrics in the text format:

| Metric | Type | Meaning |
|---|---|---|
| `quiz_questions_asked_total` | counter | questions asked since the server started |
| `quiz_answers_total` | counter | answers recorded, changed answers included |
| `quiz_rooms_open` | gauge | rooms that are open |
| `quiz_teachers_connected` | gauge | teachers with the presentation view open or who used the API in the last 30 seconds (`quiz ask` asks every second while it waits) |
| `quiz_students_connected` | gauge | distinct students with a room open in a browser |

The counters start from zero whenever the server restarts.

### Security notes

* Every student-facing page and every API endpoint requires an OIDC login. The
  only exceptions are `/healthz`, `/metrics` (aggregate numbers only), the two
  static files and `/api/v1/oidc`, which just tells the CLI where to log in.
* The **presentation view** (`/d`) requires the OIDC login too and shows
  only the room of the teacher logged in, so nobody else can watch the
  question before it is closed or close it. On a shared machine driving the
  projector, log out of the browser session (`/logout`) after the lecture.
* Per-answer counts are only published once the question is closed, so students
  cannot watch the distribution while they are answering.
* Session cookies are signed with a key generated at startup, `HttpOnly`,
  `SameSite=Lax` and, when the public URL is HTTPS, `Secure`.
* Access tokens presented by the CLI are verified against the provider's
  signing keys, with issuer, audience (the server's client ID) and expiry
  checked. ID tokens are refused: they are meant for the client that logged
  in, not for the API.
* Only teachers, given by `--teachers` or `--teacher-roles`, may ask
  questions, and a question can only be closed or exported by the teacher who
  asked it. The server refuses to start with neither of them unless
  `--allow-any-teacher` says that everybody who can log in may ask.
* A question is Markdown, but HTML written in it is escaped rather than
  rendered, and links that could run a script, such as `javascript:` ones,
  are left as plain text, so a question cannot bring scripts into the
  students' browsers.
* Every response carries a `Content-Security-Policy` that allows scripts
  only from the server itself and forbids showing the pages in frames of
  other sites, and a `Referrer-Policy` that keeps the URL of a room, which
  is enough to enter it, from going to the sites a question links to.
* A room code has only six digits, so after 10 wrong codes in a minute, a
  login cannot enter any code, not even the right one, until the minute is
  over. Guessing every code would take one login about 70 days.

### Troubleshooting

| Symptom | Cause |
| --- | --- |
| `OIDC discovery at … failed` at startup | wrong `--oidc-issuer`, or the provider is unreachable; the issuer must be the URL *without* `/.well-known/openid-configuration` |
| Login ends with `redirect_uri` mismatch | `<public URL>/auth/callback` is not registered with the provider |
| `not logged in: the ID token is not valid` | the cached token expired and could not be refreshed — `quiz login` |
| `not allowed: … is not allowed to ask questions` | the login is not in `--teachers` and has none of the `--teacher-roles` |
| `neither --teachers nor --teacher-roles given` at startup | list the teachers or their roles, or pass `--allow-any-teacher` |
| Asked to log in again and again, or the code form comes back after submitting | the server is being reached under a different host name than `--public-url`, so the session cookie does not come back |
| The answer count does not move | the reverse proxy buffers the event streams; see `deploy/nginx.conf.example` |
| The QR code leads nowhere | `--public-url` does not match how students reach the server |
| ``no `---` separator found`` | the Markdown file has no horizontal rule before the answers |

## Development

For those working on the code.

### Where each requirement is implemented

| # | Requirement | Implementation |
| --- | --- | --- |
| 1 | HTTP server plus a CLI for teachers | `quiz-server` (`server/`) and `quiz` (`cli/`) |
| 2 | Server reachable under a public URL | `--public-url`, plus `deploy/` for the reverse proxy, systemd, Docker and NixOS |
| 3 | The CLI talks to the server over an HTTP API | `common/src/api.rs`, `cli/src/client.rs`, routes under `/api/v1` |
| 4 | No state on disk | `server/src/state.rs` keeps questions, answers and sessions in memory only; `--state-file` (off by default, `server/src/persist.rs`) opts out |
| 5 | All operations logged to a file by a logging framework | `tracing` with a file and a stderr layer, set up in `init_logging` (`server/src/lib.rs`) |
| 6 | Authorization via OIDC | `server/src/auth.rs` (browser sessions, ID-token checks), `cli/src/auth.rs` (loopback login) |
| 7 | Question read from Markdown, shown in a browser, URL printed otherwise | `cli/src/main.rs`: `ask` and `show_in_browser` |
| 8 | Answers are the top-level list items after `---` | `common/src/question.rs` (`parse`, and `shuffle_answers` for `--shuffle`) |
| 9 | QR code with the answer URL and a random question code | `server/src/display.rs` (`qr_svg`), room URL and code generated in `state.rs` |
| 10 | Main page asks for the code and redirects to the QR URL | `server/src/web.rs`: `index`, `join` and `room` |
| 11 | Live update of the number of answers | `server/src/live.rs` (server-sent events), followed by `server/static/app.js` and by `quiz ask` (`/api/v1/questions/{id}/events`) |
| 12 | Closing shows a bar graph and writes a CSV of logins and answers | `api::close_question`, `templates/results.html`, `cli/src/report.rs` |

### How the code is organized

| Path | What is in it |
| --- | --- |
| `common/src/question.rs` | parsing a question from Markdown |
| `common/src/api.rs` | the JSON types of the HTTP API |
| `common/src/highlight.rs` | syntax highlighting of code blocks, as CSS classes |
| `server/src/config.rs` | command line and environment options |
| `server/src/auth.rs` | OIDC: login in the browser, token checks for the CLI |
| `server/src/state.rs` | the in-memory questions, answers and sessions |
| `server/src/persist.rs` | saving them over a restart with `--state-file` |
| `server/src/web.rs` | the student pages |
| `cli/src/cli.rs` | the clap command line, shared with `cli/build.rs` |
| `cli/src/config.rs` | the configuration directory, and default option values from `quiz.toml` and `config.toml` in it |
| `cli/build.rs` | writes the shell completions during the build |
| `server/src/display.rs` | the presentation view and the QR code |
| `server/src/live.rs` | the server-sent event streams |
| `server/src/metrics.rs` | the Prometheus metrics at `/metrics` |
| `server/src/api.rs` | the API used by the CLI |
| `server/templates`, `server/static` | HTML, CSS and the live-update script |
| `server/src/i18n.rs`, `server/locales` | the languages of the web pages and their Fluent texts |
| `cli/src/auth.rs` | the loopback OIDC login and the token cache |
| `cli/src/report.rs` | terminal output and the CSV export |
| `testsupport/` | mock OIDC provider: the tests' fixture and the `mock-idp` binary |
| `scripts/`, `misc/` | helper scripts, and the Midnight Commander menu |

### Tests

```sh
cargo test                                  # everything
cargo test -p ctu-quiz-common               # the Markdown parser
cargo test -p quiz-server --test e2e        # a whole question, over HTTP
cargo test -p ctu-quiz --test cli            # drives the compiled binary
```

The tests need no credentials and no network: `testsupport` starts a mock OIDC
provider that serves a discovery document and a JWKS and signs real RS256 ID
tokens, so the actual OIDC code paths are exercised. `cargo test -p ctu-quiz`
runs the real `quiz` binary, including the loopback login and the CSV export.

`nix flake check` builds the package, which runs all of the above, and the
development shell. On Linux it also boots a NixOS VM with the module
(`nix/test.nix`), which needs KVM: the server logs in against `mock-idp` and
saves its state over a restart.

`QUIZ_DUMP_PAGES=/tmp/pages cargo test -p quiz-server --test e2e` additionally
saves the rendered pages with the stylesheet inlined, so they can be opened
straight from disk to check the styling and the highlighting.

### Contributing

Questions, bug reports and merge or pull requests are welcome on
[GitHub](https://github.com/wentasah/ctu-quiz) or
[CTU/FEE GitLab](https://gitlab.fel.cvut.cz/sojkam1/quiz).
