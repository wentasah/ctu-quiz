// The command line of `quiz`, and nothing else.
//
// It is a file of its own because `build.rs` includes it verbatim to
// generate the shell completion scripts. Everything here therefore has to
// make sense outside the crate as well: no `crate::`, no other modules, and
// no inner doc comments, which an `include!` does not allow.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use url::Url;

/// Ask students a question and collect their answers.
#[derive(Debug, Parser)]
#[command(name = "quiz", version, about, long_about = None)]
pub struct Cli {
    /// Base URL of the quiz server.
    #[arg(
        long,
        short = 's',
        env = "QUIZ_SERVER",
        default_value = "http://localhost:8080",
        global = true
    )]
    pub server: Url,

    /// Never try to open a browser, just print the URLs.
    #[arg(long, global = true)]
    pub no_browser: bool,

    /// Port the OIDC login listens on; 0 picks a free one. Ignored when the
    /// server prescribes a redirect URI, whose port is used instead.
    #[arg(long, env = "QUIZ_LOGIN_PORT", default_value_t = 0, global = true)]
    pub login_port: u16,

    /// When to color the output: `auto` colors it when it goes to a
    /// terminal and the `NO_COLOR` environment variable is unset or empty.
    #[arg(
        long,
        value_name = "WHEN",
        env = "QUIZ_COLOR",
        default_value = "auto",
        global = true
    )]
    pub color: clap::ColorChoice,

    /// Never color the output; the same as `--color never`.
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Write the points of the room also as a zip that BRUTE
    /// (https://brute.fel.cvut.cz) imports, next to the room CSV. Needs a
    /// CLI built with the `brute` feature, which is on by default.
    #[cfg(feature = "brute")]
    #[arg(long, env = "QUIZ_BRUTE", global = true)]
    pub brute: bool,

    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    /// The color choice that `--color` and `--no-color` make together.
    pub fn color_choice(&self) -> clap::ColorChoice {
        if self.no_color {
            clap::ColorChoice::Never
        } else {
            self.color
        }
    }

    /// Whether to write the points of the room also for BRUTE; never
    /// without the `brute` feature.
    pub fn brute(&self) -> bool {
        #[cfg(feature = "brute")]
        return self.brute;
        #[cfg(not(feature = "brute"))]
        return false;
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Ask a question, show it to students and save their answers.
    Ask {
        /// Markdown file with the question.
        file: PathBuf,
        /// Where to write the answers; defaults to the question file name
        /// followed by the date and time.
        #[arg(long, short)]
        output: Option<PathBuf>,
        /// Directory to write the answers and the points of the room to,
        /// instead of the one with the question file. It is created if it
        /// does not exist.
        #[arg(long, short = 'd', value_name = "DIR", conflicts_with = "output")]
        output_dir: Option<PathBuf>,
        /// Write the answers and the points of the room into a directory named
        /// like the room, `room_` plus the date and time it was opened and its
        /// code, so that every question of one lecture ends up together. It
        /// is created next to the question file or in `--output-dir`. Should
        /// the server know of no room, the results are saved as without it.
        #[arg(long, conflicts_with = "output")]
        room_dir: bool,
        /// Close the question automatically after this many seconds, counted
        /// from when the presentation view first shows it. Space pauses and
        /// resumes the countdown.
        #[arg(long, value_name = "SECONDS")]
        close_after: Option<u64>,
        /// Keep the question text off the students' own screens.
        ///
        /// They read it from the projector and only tap an answer on their
        /// phone, which makes it a lot more work to paste the question into
        /// a chatbot.
        #[arg(long)]
        hide_question: bool,
        /// Keep the answers off the students' own screens as well, leaving
        /// them the bare labels `A`, `B`, `C`, ... to answer with.
        #[arg(long)]
        hide_answers: bool,
        /// Show nothing but the answer labels: the same as passing both
        /// `--hide-question` and `--hide-answers`.
        #[arg(long)]
        labels_only: bool,
        /// Put the answers in a random order.
        ///
        /// Everybody sees the same order - the projector, every phone and
        /// the CSV - but asking the same file again shuffles anew, so the
        /// correct answer is not in the same place as last year.
        #[arg(long)]
        shuffle: bool,
        /// Do not ring the terminal bell when every student in the room has
        /// answered.
        #[arg(long)]
        no_bell: bool,
        /// Do not clear the terminal before showing the question.
        #[arg(long)]
        no_clear: bool,
    },
    /// Show how a Markdown file is parsed, without contacting the server.
    Parse {
        /// Markdown file with the question.
        file: PathBuf,
    },
    /// Log in to the quiz server and remember the token.
    Login,
    /// Close the room students are in and forget the remembered token.
    Logout {
        /// Log out of all servers.
        #[arg(long)]
        all: bool,
    },
    /// Show who this tool is logged in as.
    Whoami,
    /// Show the room students are in and the questions kept in it.
    Status {
        /// List, instead of the room, every student who is in it or answered
        /// a question kept in it, whether they are there now, how many questions they
        /// answered and their points.
        #[arg(long)]
        students: bool,
        /// How to print the students.
        #[arg(long, value_enum, default_value_t, requires = "students")]
        format: Format,
    },
    /// Close the whole room or a question and save its answers.
    Close {
        /// Question id, as printed by `quiz ask` or `quiz status`.
        ///
        /// Without it the room is closed instead: the page students have
        /// open stops working, the questions asked in it are removed from
        /// the server and the next question starts a room with a new code.
        /// The teacher stays logged in.
        id: Option<String>,
        /// Where to write the answers of the question being closed.
        #[arg(long, short)]
        output: Option<PathBuf>,
    },
    /// Award a student points by hand, for something done outside the quiz.
    ///
    /// The points show up in the room CSV in a column of their own, named
    /// by ID. Real questions are never changed: when ID is the file name of
    /// one, or the student has points under ID already, they go under
    /// `ID#2`, `ID#3`, ... instead.
    Award {
        /// Login of the student, as `quiz status --students` lists it.
        login: String,
        /// Points to award; may be negative or have decimals.
        #[arg(allow_negative_numbers = true)]
        points: f64,
        /// Name of the column, usually the file name of the question the
        /// points are for; `manual` when left out.
        id: Option<String>,
        /// Directory to write the points of the room to, instead of the
        /// current one. It is created if it does not exist.
        #[arg(long, short = 'd', value_name = "DIR")]
        output_dir: Option<PathBuf>,
        /// Write the points of the room into the directory named like the
        /// room, as `quiz ask --room-dir` does, in the current directory or
        /// in `--output-dir`.
        #[arg(long)]
        room_dir: bool,
    },
    /// Mark the correct answers in the results of a closed question.
    ///
    /// `quiz ask` offers this itself once the question is closed; this is
    /// for when it was interrupted before.
    Reveal {
        /// Question id, as printed by `quiz ask`.
        id: String,
    },
}

/// Output format of `quiz status --students`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    /// A table for people to read.
    #[default]
    Text,
    /// A JSON array of students.
    Json,
    /// A JSON object per student, one on each line.
    Jsonl,
    /// CSV with a header line.
    Csv,
}
