//! Lock In study planner: schedule generation, missed-task replanning, light day, exam mode, and progress tracking.
use crate::date::Date;
use crate::store;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

pub const PLAN_START: Date = Date { y: 2027, m: 1, d: 1 };
pub const PLAN_END: Date = Date { y: 2027, m: 8, d: 31 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Category {
    PythonAndProblems,
    Core,
    Project,
    Aptitude,
}

impl Category {
    pub const ALL: [Category; 4] = [Category::PythonAndProblems, Category::Core, Category::Project, Category::Aptitude];

    pub fn label(self) -> &'static str {
        match self {
            Category::PythonAndProblems => "Python & DSA",
            Category::Core => "Core CS",
            Category::Project => "Project",
            Category::Aptitude => "Aptitude & Mocks",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Category::PythonAndProblems => "Python & DSA",
            Category::Core => "Core CS",
            Category::Project => "Project",
            Category::Aptitude => "Aptitude",
        }
    }

    fn priority(self) -> u8 {
        match self {
            Category::PythonAndProblems => 0,
            Category::Core => 1,
            Category::Project => 2,
            Category::Aptitude => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskKind {
    PythonLesson,
    WritingCode,
    Revision,
    Problem,
    ReSolve,
    Core,
    Project,
    Aptitude,
    TimedSet,
    Mock,
    OneOff,
    ExamReSolve,
    Custom,
}

impl TaskKind {
    pub fn is_plan(self) -> bool {
        self != TaskKind::Custom
    }

    pub fn is_droppable_late(self) -> bool {
        matches!(self, TaskKind::Aptitude | TaskKind::TimedSet | TaskKind::Mock)
    }

    pub fn is_light_eligible(self) -> bool {
        matches!(self, TaskKind::PythonLesson | TaskKind::WritingCode | TaskKind::Problem | TaskKind::ReSolve | TaskKind::Revision | TaskKind::ExamReSolve)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub minutes: u16,
    pub original_minutes: u16,
    pub category: Category,
    pub kind: TaskKind,
    pub first_scheduled: Date,
    pub scheduled: Date,
    pub done: bool,
    #[serde(default)]
    pub dropped: bool,
    #[serde(default)]
    pub at_risk: bool,
    #[serde(default)]
    pub url: Option<String>,
}

impl Task {
    pub fn moved(&self) -> bool {
        self.scheduled != self.first_scheduled
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RangeKind {
    Mst,
    EndSem,
    Holiday,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateRange {
    pub label: String,
    pub start: Date,
    pub end: Date,
    pub kind: RangeKind,
}

impl DateRange {
    pub fn contains(&self, d: Date) -> bool {
        d >= self.start && d <= self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExamKind {
    Mst,
    EndSem,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudySettings {
    /// Follow the period-by-period Daily routine in PLAN.md until the user edits hours manually.
    pub auto_hours: bool,
    pub weekday_minutes: u16,
    pub saturday_minutes: u16,
    pub sunday_minutes: u16,
    pub exams: Vec<DateRange>,
    pub holidays: Vec<DateRange>,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            auto_hours: true,
            weekday_minutes: 120,
            saturday_minutes: 60,
            sunday_minutes: 180,
            exams: vec![
                DateRange { label: "MST-1".into(), start: Date::new(2027, 3, 1), end: Date::new(2027, 3, 5), kind: RangeKind::Mst },
                DateRange { label: "MST-2".into(), start: Date::new(2027, 4, 12), end: Date::new(2027, 4, 17), kind: RangeKind::Mst },
                DateRange { label: "End-sems".into(), start: Date::new(2027, 5, 11), end: Date::new(2027, 6, 12), kind: RangeKind::EndSem },
            ],
            holidays: vec![
                DateRange { label: "Holiday".into(), start: Date::new(2027, 1, 26), end: Date::new(2027, 1, 26), kind: RangeKind::Holiday },
                DateRange { label: "Moonstone".into(), start: Date::new(2027, 2, 4), end: Date::new(2027, 2, 6), kind: RangeKind::Holiday },
                DateRange { label: "Holiday".into(), start: Date::new(2027, 3, 6), end: Date::new(2027, 3, 6), kind: RangeKind::Holiday },
                DateRange { label: "Holiday".into(), start: Date::new(2027, 3, 9), end: Date::new(2027, 3, 9), kind: RangeKind::Holiday },
                DateRange { label: "Holiday".into(), start: Date::new(2027, 3, 22), end: Date::new(2027, 3, 22), kind: RangeKind::Holiday },
                DateRange { label: "Holiday".into(), start: Date::new(2027, 3, 26), end: Date::new(2027, 3, 27), kind: RangeKind::Holiday },
                DateRange { label: "Holiday".into(), start: Date::new(2027, 4, 14), end: Date::new(2027, 4, 14), kind: RangeKind::Holiday },
                DateRange { label: "Holiday".into(), start: Date::new(2027, 4, 19), end: Date::new(2027, 4, 19), kind: RangeKind::Holiday },
            ],
        }
    }
}

impl StudySettings {
    pub fn exam_on(&self, d: Date) -> Option<(&DateRange, ExamKind)> {
        let r = self.exams.iter().find(|r| r.contains(d))?;
        let kind = match r.kind {
            RangeKind::EndSem => ExamKind::EndSem,
            _ => ExamKind::Mst,
        };
        Some((r, kind))
    }

    pub fn holiday_on(&self, d: Date) -> Option<&DateRange> {
        self.holidays.iter().find(|r| r.contains(d))
    }

    /// Daily study budget in minutes for `d` (before extra replanning allowance).
    pub fn daily_minutes(&self, d: Date) -> u16 {
        if let Some((_, kind)) = self.exam_on(d) {
            return match kind {
                ExamKind::Mst => 30,
                ExamKind::EndSem => 20,
            };
        }
        let wd = d.weekday();
        if !self.auto_hours {
            return match wd {
                5 => self.saturday_minutes,
                6 => self.sunday_minutes,
                _ => self.weekday_minutes,
            };
        }
        if wd == 5 {
            return 60;
        }
        if d <= Date::new(2027, 1, 10) {
            if wd == 6 {
                180
            } else {
                120
            }
        } else if d <= Date::new(2027, 1, 17) {
            if wd == 6 {
                180
            } else {
                150
            }
        } else if d <= Date::new(2027, 1, 31) {
            if wd == 6 {
                180
            } else {
                120
            }
        } else if d < Date::new(2027, 6, 14) {
            if wd == 6 {
                180
            } else {
                150
            }
        } else {
            180
        }
    }

    /// Extra overflow minutes allowed when catching up on missed tasks.
    pub fn extra_minutes(&self, d: Date) -> u16 {
        if self.exam_on(d).is_some() {
            return 0;
        }
        match d.weekday() {
            5 => 0,
            6 => 60,
            _ => 30,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightSession {
    pub day: Date,
    pub source_task_id: u64,
    pub title: String,
    pub minutes: u16,
    pub done: bool,
    #[serde(default)]
    pub moved_ids: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudyState {
    pub initialized: bool,
    pub plan_version: u32,
    pub next_id: u64,
    pub settings: StudySettings,
    pub tasks: Vec<Task>,
    pub light: Option<LightSession>,
    pub light_days_done: Vec<Date>,
    pub total_plan_minutes: u32,
    pub last_replanned: Option<Date>,
}

impl Default for StudyState {
    fn default() -> Self {
        Self { initialized: false, plan_version: 0, next_id: 1, settings: StudySettings::default(), tasks: vec![], light: None, light_days_done: vec![], total_plan_minutes: 0, last_replanned: None }
    }
}

pub const CURRENT_PLAN_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub bar: f32,
    pub marker: f32,
    pub completed_minutes: u32,
    pub scheduled_to_today_minutes: u32,
    pub total_minutes: u32,
}

#[derive(Clone, Copy)]
enum Diff {
    Easy,
    Medium,
    Hard,
}

impl Diff {
    fn minutes(self) -> u16 {
        match self {
            Diff::Easy => 45,
            Diff::Medium => 60,
            Diff::Hard => 90,
        }
    }
}

struct ProblemSpec {
    title: &'static str,
    diff: Diff,
    slug: &'static str,
}

const fn prob(title: &'static str, diff: Diff, slug: &'static str) -> ProblemSpec {
    ProblemSpec { title, diff, slug }
}

/// The 75 sheet problems in PLAN.md order, with LeetCode difficulty labels and URLs from DSA_SHEET.txt.
const WEEKS: &[(Date, &[ProblemSpec], Option<&str>)] = &[
    // Jan 18
    (
        Date { y: 2027, m: 1, d: 18 },
        &[prob("Contains Duplicate", Diff::Easy, "contains-duplicate"), prob("Two Sum", Diff::Easy, "two-sum"), prob("Valid Anagram", Diff::Easy, "valid-anagram")],
        Some("Learn time complexity"),
    ),
    // Jan 25
    (
        Date { y: 2027, m: 1, d: 25 },
        &[
            prob("Best Time to Buy and Sell Stock", Diff::Easy, "best-time-to-buy-and-sell-stock"),
            prob("Valid Palindrome", Diff::Easy, "valid-palindrome"),
            prob("Binary Search", Diff::Easy, "binary-search"),
        ],
        Some("Revision"),
    ),
    // Feb 1
    (
        Date { y: 2027, m: 2, d: 1 },
        &[
            prob("Product of Array Except Self", Diff::Medium, "product-of-array-except-self"),
            prob("Maximum Subarray", Diff::Medium, "maximum-subarray"),
            prob("Group Anagrams", Diff::Medium, "group-anagrams"),
            prob("Longest Consecutive Sequence", Diff::Medium, "longest-consecutive-sequence"),
        ],
        None,
    ),
    // Feb 8
    (
        Date { y: 2027, m: 2, d: 8 },
        &[
            prob("3Sum", Diff::Medium, "3sum"),
            prob("Container With Most Water", Diff::Medium, "container-with-most-water"),
            prob("Longest Substring Without Repeating Characters", Diff::Medium, "longest-substring-without-repeating-characters"),
            prob("Longest Repeating Character Replacement", Diff::Medium, "longest-repeating-character-replacement"),
        ],
        None,
    ),
    // Feb 15
    (
        Date { y: 2027, m: 2, d: 15 },
        &[
            prob("Subarray Sum Equals K", Diff::Medium, "subarray-sum-equals-k"),
            prob("Longest Palindromic Substring", Diff::Medium, "longest-palindromic-substring"),
            prob("Search in Rotated Sorted Array", Diff::Medium, "search-in-rotated-sorted-array"),
            prob("Find Minimum in Rotated Sorted Array", Diff::Medium, "find-minimum-in-rotated-sorted-array"),
        ],
        None,
    ),
    // Feb 22
    (
        Date { y: 2027, m: 2, d: 22 },
        &[
            prob("Reverse Linked List", Diff::Easy, "reverse-linked-list"),
            prob("Linked List Cycle", Diff::Easy, "linked-list-cycle"),
            prob("Middle of the Linked List", Diff::Easy, "middle-of-the-linked-list"),
            prob("Merge Two Sorted Lists", Diff::Easy, "merge-two-sorted-lists"),
        ],
        None,
    ),
    // Mar 1 (MST-1)
    (Date { y: 2027, m: 3, d: 1 }, &[], None),
    // Mar 8
    (
        Date { y: 2027, m: 3, d: 8 },
        &[
            prob("Remove Nth Node From End of List", Diff::Medium, "remove-nth-node-from-end-of-list"),
            prob("Reorder List", Diff::Medium, "reorder-list"),
            prob("Valid Parentheses", Diff::Easy, "valid-parentheses"),
            prob("Implement Queue Using Stacks", Diff::Easy, "implement-queue-using-stacks"),
        ],
        Some("Resume v1"),
    ),
    // Mar 15
    (
        Date { y: 2027, m: 3, d: 15 },
        &[
            prob("Min Stack", Diff::Medium, "min-stack"),
            prob("Evaluate Reverse Polish Notation", Diff::Medium, "evaluate-reverse-polish-notation"),
            prob("Daily Temperatures", Diff::Medium, "daily-temperatures"),
            prob("Search a 2D Matrix", Diff::Medium, "search-a-2d-matrix"),
        ],
        None,
    ),
    // Mar 22
    (
        Date { y: 2027, m: 3, d: 22 },
        &[
            prob("Koko Eating Bananas", Diff::Medium, "koko-eating-bananas"),
            prob("Find First and Last Position of Element in Sorted Array", Diff::Medium, "find-first-and-last-position-of-element-in-sorted-array"),
            prob("Single Number", Diff::Easy, "single-number"),
            prob("Missing Number", Diff::Easy, "missing-number"),
        ],
        None,
    ),
    // Mar 29
    (
        Date { y: 2027, m: 3, d: 29 },
        &[
            prob("Maximum Depth of Binary Tree", Diff::Easy, "maximum-depth-of-binary-tree"),
            prob("Invert Binary Tree", Diff::Easy, "invert-binary-tree"),
            prob("Diameter of Binary Tree", Diff::Easy, "diameter-of-binary-tree"),
            prob("Binary Tree Level Order Traversal", Diff::Medium, "binary-tree-level-order-traversal"),
        ],
        None,
    ),
    // Apr 5
    (
        Date { y: 2027, m: 4, d: 5 },
        &[
            prob("Validate Binary Search Tree", Diff::Medium, "validate-binary-search-tree"),
            prob("Lowest Common Ancestor of a Binary Search Tree", Diff::Medium, "lowest-common-ancestor-of-a-binary-search-tree"),
            prob("Implement Trie (Prefix Tree)", Diff::Medium, "implement-trie-prefix-tree"),
            prob("Subsets", Diff::Medium, "subsets"),
        ],
        None,
    ),
    // Apr 12 (MST-2)
    (Date { y: 2027, m: 4, d: 12 }, &[], None),
    // Apr 19
    (
        Date { y: 2027, m: 4, d: 19 },
        &[
            prob("Permutations", Diff::Medium, "permutations"),
            prob("Combination Sum", Diff::Medium, "combination-sum"),
            prob("Kth Largest Element in an Array", Diff::Medium, "kth-largest-element-in-an-array"),
            prob("Top K Frequent Elements", Diff::Medium, "top-k-frequent-elements"),
        ],
        None,
    ),
    // Apr 26
    (
        Date { y: 2027, m: 4, d: 26 },
        &[
            prob("K Closest Points to Origin", Diff::Medium, "k-closest-points-to-origin"),
            prob("Task Scheduler", Diff::Medium, "task-scheduler"),
            prob("Merge Intervals", Diff::Medium, "merge-intervals"),
            prob("Insert Interval", Diff::Medium, "insert-interval"),
        ],
        Some("30 April readiness check: solve 1 easy in 35 min"),
    ),
    // May 3
    (
        Date { y: 2027, m: 5, d: 3 },
        &[prob("Number of 1 Bits", Diff::Easy, "number-of-1-bits"), prob("Counting Bits", Diff::Easy, "counting-bits"), prob("Reverse Bits", Diff::Easy, "reverse-bits")],
        Some("Exam preparation"),
    ),
    // May 10..Jun 7 (End-sems 11 May-12 Jun; May 10 gets an old problem re-solve)
    (Date { y: 2027, m: 5, d: 10 }, &[], None),
    (Date { y: 2027, m: 5, d: 17 }, &[], None),
    (Date { y: 2027, m: 5, d: 24 }, &[], None),
    (Date { y: 2027, m: 5, d: 31 }, &[], None),
    (Date { y: 2027, m: 6, d: 7 }, &[], None),
    // Jun 14
    (
        Date { y: 2027, m: 6, d: 14 },
        &[
            prob("Number of Islands", Diff::Medium, "number-of-islands"),
            prob("Clone Graph", Diff::Medium, "clone-graph"),
            prob("Course Schedule", Diff::Medium, "course-schedule"),
            prob("Rotting Oranges", Diff::Medium, "rotting-oranges"),
        ],
        None,
    ),
    // Jun 21
    (
        Date { y: 2027, m: 6, d: 21 },
        &[
            prob("Pacific Atlantic Water Flow", Diff::Medium, "pacific-atlantic-water-flow"),
            prob("Network Delay Time", Diff::Medium, "network-delay-time"),
            prob("Redundant Connection", Diff::Medium, "redundant-connection"),
            prob("Climbing Stairs", Diff::Easy, "climbing-stairs"),
        ],
        None,
    ),
    // Jun 28
    (
        Date { y: 2027, m: 6, d: 28 },
        &[
            prob("House Robber", Diff::Medium, "house-robber"),
            prob("Coin Change", Diff::Medium, "coin-change"),
            prob("Unique Paths", Diff::Medium, "unique-paths"),
            prob("Longest Increasing Subsequence", Diff::Medium, "longest-increasing-subsequence"),
        ],
        None,
    ),
    // Jul 5
    (
        Date { y: 2027, m: 7, d: 5 },
        &[
            prob("Longest Common Subsequence", Diff::Medium, "longest-common-subsequence"),
            prob("Sort an Array", Diff::Medium, "sort-an-array"),
            prob("Largest Number", Diff::Medium, "largest-number"),
            prob("Meeting Rooms II", Diff::Medium, "meeting-rooms-ii"),
        ],
        None,
    ),
    // Jul 12
    (
        Date { y: 2027, m: 7, d: 12 },
        &[
            prob("Sum of Two Integers", Diff::Medium, "sum-of-two-integers"),
            prob("Word Search II", Diff::Hard, "word-search-ii"),
            prob("Largest Rectangle in Histogram", Diff::Hard, "largest-rectangle-in-histogram"),
        ],
        Some("Finish project"),
    ),
    // Jul 19
    (
        Date { y: 2027, m: 7, d: 19 },
        &[
            prob("Word Ladder", Diff::Hard, "word-ladder"),
            prob("Merge K Sorted Lists", Diff::Hard, "merge-k-sorted-lists"),
            prob("Find Median from Data Stream", Diff::Hard, "find-median-from-data-stream"),
        ],
        Some("Final resume"),
    ),
];

type JanTask = (&'static str, u16, TaskKind);

/// Exact 1-17 January 2027 daily plan from PLAN.md (Saturdays included).
const JAN_1_TO_17: &[(u8, &[JanTask])] = &[
    (
        1,
        &[
            ("Set up Python, run a file, print", 30, TaskKind::PythonLesson),
            ("Variables and data types", 40, TaskKind::PythonLesson),
            ("Input and type conversion, 5 small programs", 50, TaskKind::WritingCode),
        ],
    ),
    (2, &[("Arithmetic and comparison operators", 30, TaskKind::PythonLesson), ("Write a calculator and a unit converter", 30, TaskKind::WritingCode)]),
    (
        3,
        &[
            ("if, elif, else", 45, TaskKind::PythonLesson),
            ("Logical operators and nested conditions", 45, TaskKind::PythonLesson),
            ("Even or odd, largest of three, grade, leap year", 90, TaskKind::WritingCode),
        ],
    ),
    (
        4,
        &[
            ("for loops and range", 35, TaskKind::PythonLesson),
            ("Keeping a running sum and count", 35, TaskKind::PythonLesson),
            ("Multiplication table, factorial, sum of even numbers", 50, TaskKind::WritingCode),
        ],
    ),
    (5, &[("while loops", 35, TaskKind::PythonLesson), ("break and continue", 25, TaskKind::PythonLesson), ("Reverse a number, palindrome number, guessing game", 60, TaskKind::WritingCode)]),
    (6, &[("Nested loops", 35, TaskKind::PythonLesson), ("Star and number patterns", 35, TaskKind::WritingCode), ("Check for a prime, list primes up to N", 50, TaskKind::WritingCode)]),
    (
        7,
        &[("Lists: index, value and slicing", 40, TaskKind::PythonLesson), ("List methods", 30, TaskKind::PythonLesson), ("Largest and second largest without max or sort", 50, TaskKind::WritingCode)],
    ),
    (8, &[("Loop by value, by index and with enumerate", 40, TaskKind::PythonLesson), ("Linear search", 30, TaskKind::PythonLesson), ("Reverse a list, remove duplicates", 50, TaskKind::WritingCode)]),
    (9, &[("Rewrite 2 programs from this week without looking", 30, TaskKind::WritingCode), ("Note what you got stuck on", 30, TaskKind::Revision)]),
    (
        10,
        &[("Functions and parameters", 45, TaskKind::PythonLesson), ("return compared with print", 45, TaskKind::PythonLesson), ("Turn 5 earlier programs into functions", 90, TaskKind::WritingCode)],
    ),
    (
        11,
        &[
            ("String indexing and slicing", 45, TaskKind::PythonLesson),
            ("split, join, lower and other methods", 45, TaskKind::PythonLesson),
            ("Count vowels, check a palindrome word", 60, TaskKind::WritingCode),
        ],
    ),
    (12, &[("Dictionaries", 45, TaskKind::PythonLesson), ("Looping over a dictionary, get", 45, TaskKind::PythonLesson), ("Count word frequency", 60, TaskKind::WritingCode)]),
    (13, &[("Tuples", 30, TaskKind::PythonLesson), ("Sets", 45, TaskKind::PythonLesson), ("Common elements, unique items", 75, TaskKind::WritingCode)]),
    (14, &[("sort, sorted and key", 45, TaskKind::PythonLesson), ("List comprehensions", 45, TaskKind::PythonLesson), ("Sort names by length, students by marks", 60, TaskKind::WritingCode)]),
    (
        15,
        &[
            ("Errors, tracebacks, try and except", 45, TaskKind::PythonLesson),
            ("Debugging with the VS Code debugger", 45, TaskKind::PythonLesson),
            ("Fix broken versions of your own programs", 60, TaskKind::WritingCode),
        ],
    ),
    (16, &[("Dry-run 2 programs on paper", 30, TaskKind::Revision), ("Revise your weakest topic", 30, TaskKind::Revision)]),
    (
        17,
        &[
            ("Time complexity basics", 45, TaskKind::PythonLesson),
            ("Unaided test: second largest, word frequency, pair with a target sum", 90, TaskKind::WritingCode),
            ("Review mistakes, set up LeetCode", 45, TaskKind::Revision),
        ],
    ),
];

fn problem_url(slug: &str) -> String {
    format!("https://leetcode.com/problems/{slug}/")
}

fn core_subject_for(d: Date) -> &'static str {
    if d < Date::new(2027, 7, 5) {
        "OS"
    } else if d < Date::new(2027, 7, 12) {
        "DBMS"
    } else if d < Date::new(2027, 7, 19) {
        "Networks"
    } else if d < Date::new(2027, 7, 26) {
        "OOP"
    } else {
        match ((d.days() - Date::new(2027, 7, 26).days()) % 4) as usize {
            0 => "OS",
            1 => "DBMS",
            2 => "Networks",
            _ => "OOP",
        }
    }
}

impl StudyState {
    pub fn load(dir: &Path) -> Self {
        let mut s: Self = store::load(&dir.join("state.json"));
        if !s.initialized {
            s.generate();
            let _ = Self::save(dir, &s);
        } else if s.plan_version < CURRENT_PLAN_VERSION {
            s.upgrade_jan_plan();
            let _ = Self::save(dir, &s);
        }
        s
    }

    /// Upgrades saved plans created before the detailed 1-17 Jan table while preserving progress & custom tasks.
    pub fn upgrade_jan_plan(&mut self) {
        let jan17 = Date::new(2027, 1, 17);
        let mut done_counts = [0usize; 18];
        let mut total_counts = [0usize; 18];
        for t in &self.tasks {
            if t.kind != TaskKind::Custom && t.first_scheduled >= PLAN_START && t.first_scheduled <= jan17 {
                let d = t.first_scheduled.d as usize;
                total_counts[d] += 1;
                if t.done {
                    done_counts[d] += 1;
                }
            }
        }
        self.tasks.retain(|t| t.kind == TaskKind::Custom || t.first_scheduled > jan17 || t.first_scheduled < PLAN_START);
        for &(day_num, items) in JAN_1_TO_17 {
            let d = Date::new(2027, 1, day_num);
            let all_done = total_counts[day_num as usize] > 0 && done_counts[day_num as usize] == total_counts[day_num as usize];
            for (idx, &(title, mins, kind)) in items.iter().enumerate() {
                let id = self.alloc_id();
                let done = all_done || idx < done_counts[day_num as usize];
                self.tasks.push(Task {
                    id,
                    title: title.into(),
                    minutes: mins,
                    original_minutes: mins,
                    category: Category::PythonAndProblems,
                    kind,
                    first_scheduled: d,
                    scheduled: d,
                    done,
                    dropped: false,
                    at_risk: false,
                    url: None,
                });
            }
        }
        self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
        self.total_plan_minutes = self.tasks.iter().filter(|t| t.kind.is_plan() && t.first_scheduled <= PLAN_END).map(|t| t.original_minutes as u32).sum();
        self.plan_version = CURRENT_PLAN_VERSION;
    }

    pub fn save(dir: &Path, state: &Self) -> std::io::Result<()> {
        store::save(&dir.join("state.json"), state)
    }

    pub fn export_json(&self, path: &Path) -> std::io::Result<()> {
        store::save(path, self)
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn used_minutes_on(&self, d: Date, exclude_id: Option<u64>) -> u16 {
        self.tasks.iter().filter(|t| !t.dropped && t.scheduled == d && Some(t.id) != exclude_id).map(|t| t.minutes).sum()
    }

    fn find_slot(&self, from: Date, minutes: u16, allow_extra: bool, exclude_id: Option<u64>) -> Date {
        let mut d = from;
        let max = Date::new(2027, 12, 31);
        while d <= max {
            if self.settings.exam_on(d).is_none() {
                let cap = self.settings.daily_minutes(d) + if allow_extra { self.settings.extra_minutes(d) } else { 0 };
                if self.used_minutes_on(d, exclude_id) + minutes <= cap {
                    return d;
                }
            }
            d = d.add(1);
        }
        from
    }

    fn push_plan(&mut self, title: String, minutes: u16, category: Category, kind: TaskKind, desired: Date, url: Option<String>) {
        let id = self.alloc_id();
        let day = if kind == TaskKind::ExamReSolve { desired } else { self.find_slot(desired, minutes, false, None) };
        self.tasks.push(Task { id, title, minutes, original_minutes: minutes, category, kind, first_scheduled: day, scheduled: day, done: false, dropped: false, at_risk: false, url });
    }

    /// Creates the plan tasks once from PLAN.md and the 75-problem sheet.
    pub fn generate(&mut self) {
        if self.initialized {
            return;
        }
        self.tasks.clear();
        self.next_id = 1;
        self.light = None;
        self.light_days_done.clear();

        // 1. Exam-mode daily re-solve tasks (MST & End-sems).
        let mut d = PLAN_START;
        while d <= PLAN_END {
            if let Some((_, kind)) = self.settings.exam_on(d) {
                let mins = match kind {
                    ExamKind::Mst => 30,
                    ExamKind::EndSem => 20,
                };
                self.push_plan("Re-solve a solved problem".into(), mins, Category::PythonAndProblems, TaskKind::ExamReSolve, d, None);
            }
            d = d.add(1);
        }

        // 2. Python fundamentals (1-17 Jan, exact table from PLAN.md, Saturdays included).
        for &(day_num, items) in JAN_1_TO_17 {
            let d = Date::new(2027, 1, day_num);
            for &(title, mins, kind) in items {
                let id = self.alloc_id();
                self.tasks.push(Task {
                    id,
                    title: title.into(),
                    minutes: mins,
                    original_minutes: mins,
                    category: Category::PythonAndProblems,
                    kind,
                    first_scheduled: d,
                    scheduled: d,
                    done: false,
                    dropped: false,
                    at_risk: false,
                    url: None,
                });
            }
        }

        // 3. Weekly problems (18 Jan - 25 Jul, Mon-Fri) + "Also" Sunday one-offs (from 18 Jan).
        let mut seen_problems: Vec<&'static ProblemSpec> = vec![];
        for (week_start, problems, also) in WEEKS {
            let mut offset = 0i64;
            for p in *problems {
                while offset < 5 && self.settings.exam_on(week_start.add(offset)).is_some() {
                    offset += 1;
                }
                let day = week_start.add(offset.min(4));
                offset += 1;
                self.push_plan(p.title.into(), p.diff.minutes(), Category::PythonAndProblems, TaskKind::Problem, day, Some(problem_url(p.slug)));
                seen_problems.push(p);
            }
            if let Some(title) = also {
                let sun = week_start.add(6);
                let cat = if title.contains("Resume") || title.contains("resume") || title.contains("project") {
                    Category::Project
                } else if title.contains("check") {
                    Category::Aptitude
                } else {
                    Category::PythonAndProblems
                };
                self.push_plan((*title).into(), 60, cat, TaskKind::OneOff, sun, None);
            }
        }
        // Special day before End-sems: May 10 (Monday) "One old problem a day"
        self.push_plan("Re-solve a solved problem".into(), 30, Category::PythonAndProblems, TaskKind::ReSolve, Date::new(2027, 5, 10), None);
        // Aug 1 Sunday: Stage 1 check & full TCS mocks
        self.push_plan("Full TCS mock & Stage 1 check".into(), 60, Category::Aptitude, TaskKind::OneOff, Date::new(2027, 8, 1), None);

        // 4. Recurring tasks from App specification.
        let mut d = Date::new(2027, 2, 1);
        while d <= PLAN_END {
            if self.settings.exam_on(d).is_none() {
                let wd = d.weekday();
                if matches!(wd, 1 | 3 | 5) {
                    self.push_plan("Aptitude set".into(), 45, Category::Aptitude, TaskKind::Aptitude, d, None);
                }
                if wd == 6 && d >= Date::new(2027, 3, 15) {
                    self.push_plan("Project".into(), 90, Category::Project, TaskKind::Project, d, None);
                }
                if wd == 6 && d >= Date::new(2027, 3, 29) {
                    self.push_plan("Timed set: 2 solved problems, no help".into(), 90, Category::Aptitude, TaskKind::TimedSet, d, None);
                }
                if wd < 5 && d >= Date::new(2027, 6, 28) {
                    self.push_plan(format!("Core subject: {}", core_subject_for(d)), 45, Category::Core, TaskKind::Core, d, None);
                }
                if wd == 6 && d >= Date::new(2027, 7, 5) {
                    self.push_plan("Mock interview".into(), 45, Category::Aptitude, TaskKind::Mock, d, None);
                }
            }
            d = d.add(1);
        }

        // 5. All 75 sheet problems re-solved (30 min each), spread evenly across weekdays & Sundays over 26 Jul - 31 Aug.
        let mut resolve_days = vec![];
        let mut d = Date::new(2027, 7, 26);
        while d <= PLAN_END {
            if d.weekday() != 5 && self.settings.exam_on(d).is_none() {
                resolve_days.push(d);
            }
            d = d.add(1);
        }
        let n_days = resolve_days.len().max(1);
        for (i, p) in seen_problems.iter().enumerate() {
            let day = resolve_days[i * n_days / seen_problems.len()];
            self.push_plan(format!("Re-solve: {}", p.title), 30, Category::PythonAndProblems, TaskKind::ReSolve, day, Some(problem_url(p.slug)));
        }

        // 6. Fill spare room (18-31 Jan Saturdays and remaining spare daily minutes) with revision of solved problems.
        let mut rev_idx = 0usize;
        let mut d = Date::new(2027, 1, 18);
        while d <= PLAN_END {
            if self.settings.exam_on(d).is_none() {
                let cap = self.settings.daily_minutes(d);
                let mut used = self.used_minutes_on(d, None);
                // Add revision sessions in 30-min blocks while spare time >= 30 min (at most 2 per day, and only from problems introduced by d).
                let available: Vec<&ProblemSpec> = WEEKS.iter().filter(|(w, _, _)| *w <= d).flat_map(|(_, ps, _)| ps.iter()).collect();
                let mut added = 0;
                while !available.is_empty() && used + 30 <= cap && added < 2 {
                    let p = available[rev_idx % available.len()];
                    rev_idx += 1;
                    self.push_plan(format!("Revision: {}", p.title), 30, Category::PythonAndProblems, TaskKind::Revision, d, Some(problem_url(p.slug)));
                    used += 30;
                    added += 1;
                }
            }
            d = d.add(1);
        }

        self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
        self.total_plan_minutes = self.tasks.iter().filter(|t| t.kind.is_plan() && t.first_scheduled <= PLAN_END).map(|t| t.original_minutes as u32).sum();
        self.initialized = true;
        self.plan_version = CURRENT_PLAN_VERSION;
    }

    /// Runs on startup and whenever the date changes: collects missed tasks, drops stale sets/mocks (>7d),
    /// places backlog on earliest days with room, and reschedules 3 weeks if >6h are waiting.
    pub fn replan(&mut self, today: Date) {
        if !self.initialized {
            self.generate();
        }
        if let Some(l) = &self.light {
            if l.day < today {
                if l.done && !self.light_days_done.contains(&l.day) {
                    self.light_days_done.push(l.day);
                }
                self.light = None;
            }
        }
        if today < PLAN_START {
            self.last_replanned = Some(today);
            return;
        }

        // Collect unfinished tasks scheduled strictly before today.
        let mut missed_ids: Vec<u64> = vec![];
        for t in &mut self.tasks {
            if !t.done && !t.dropped && t.scheduled < today {
                if t.kind.is_droppable_late() && today.days() - t.first_scheduled.days() > 7 {
                    t.dropped = true;
                    t.at_risk = false;
                } else {
                    missed_ids.push(t.id);
                }
            }
        }

        let missed_minutes: u32 = self.tasks.iter().filter(|t| missed_ids.contains(&t.id)).map(|t| t.minutes as u32).sum();

        let window_end = today.add(21);
        let full_reschedule = missed_minutes > 360;

        let mut pool_ids = missed_ids;
        if full_reschedule {
            for t in &self.tasks {
                if !t.done && !t.dropped && t.kind != TaskKind::ExamReSolve && t.kind != TaskKind::Custom && t.scheduled >= today && t.scheduled <= window_end {
                    pool_ids.push(t.id);
                }
            }
        }

        let pool_set: BTreeSet<u64> = pool_ids.iter().copied().collect();
        // Temporarily move pooled tasks out of the schedule so `find_slot` calculates free room accurately.
        let sentinel = Date::new(2099, 1, 1);
        let mut order: Vec<(u8, Date, u64)> = vec![];
        for t in &mut self.tasks {
            if pool_set.contains(&t.id) {
                t.scheduled = sentinel;
                t.at_risk = false;
                order.push((t.category.priority(), t.first_scheduled, t.id));
            }
        }
        order.sort();

        for (_, _, id) in order {
            let mins = self.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.minutes);
            let slot = self.find_slot(today, mins, true, Some(id));
            if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                t.scheduled = slot;
                if full_reschedule && slot > window_end {
                    t.at_risk = true;
                }
            }
        }

        self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
        self.last_replanned = Some(today);
    }

    pub fn toggle_task(&mut self, id: u64) -> bool {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id && !t.dropped) {
            t.done ^= true;
            return true;
        }
        false
    }

    pub fn add_task(&mut self, title: String, minutes: u16, date: Date, category: Category) -> u64 {
        let id = self.alloc_id();
        self.tasks.push(Task {
            id,
            title,
            minutes: minutes.max(5),
            original_minutes: 0,
            category,
            kind: TaskKind::Custom,
            first_scheduled: date,
            scheduled: date,
            done: false,
            dropped: false,
            at_risk: false,
            url: None,
        });
        self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
        id
    }

    pub fn edit_task(&mut self, id: u64, title: String, minutes: u16, date: Date) -> bool {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id && !t.dropped) {
            t.title = title;
            t.minutes = minutes.max(5);
            t.scheduled = date;
            self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
            return true;
        }
        false
    }

    pub fn move_task(&mut self, id: u64, date: Date) -> bool {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id && !t.dropped) {
            t.scheduled = date;
            self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
            return true;
        }
        false
    }

    /// Pulls the next non-exam study day's unfinished plan tasks onto `target_day` and shifts all
    /// subsequent non-exam study days one study day earlier so there are no gaps.
    pub fn pull_next_day(&mut self, target_day: Date) -> bool {
        let mut dates: Vec<Date> = self
            .tasks
            .iter()
            .filter(|t| !t.done && !t.dropped && t.kind != TaskKind::ExamReSolve && t.kind != TaskKind::Custom && t.scheduled > target_day && self.settings.exam_on(t.scheduled).is_none())
            .map(|t| t.scheduled)
            .collect();
        dates.sort();
        dates.dedup();
        if dates.is_empty() {
            return false;
        }
        for t in &mut self.tasks {
            if !t.done && !t.dropped && t.kind != TaskKind::ExamReSolve && t.kind != TaskKind::Custom {
                if let Ok(pos) = dates.binary_search(&t.scheduled) {
                    t.scheduled = if pos == 0 { target_day } else { dates[pos - 1] };
                }
            }
        }
        self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
        true
    }

    pub fn has_future_plan_tasks(&self, after: Date) -> bool {
        self.tasks.iter().any(|t| !t.done && !t.dropped && t.kind != TaskKind::ExamReSolve && t.kind != TaskKind::Custom && t.scheduled > after && self.settings.exam_on(t.scheduled).is_none())
    }

    pub fn delete_custom_task(&mut self, id: u64) -> bool {
        let len = self.tasks.len();
        self.tasks.retain(|t| !(t.id == id && t.kind == TaskKind::Custom));
        self.tasks.len() != len
    }

    /// Activates Light day for `today`: keeps one 30-min session of the day's first problem or lesson,
    /// and treats the remaining unfinished tasks on `today` as missed (moved forward).
    pub fn activate_light_day(&mut self, today: Date) -> bool {
        if self.light.as_ref().is_some_and(|l| l.day == today) {
            return false;
        }
        let today_unfinished: Vec<(u64, String, bool)> =
            self.tasks.iter().filter(|t| !t.done && !t.dropped && t.scheduled == today).map(|t| (t.id, t.title.clone(), t.kind.is_light_eligible())).collect();
        let Some((src_id, title, _)) = today_unfinished.iter().find(|x| x.2).or(today_unfinished.first()).cloned() else {
            return false;
        };
        // Move today's unfinished tasks forward starting tomorrow (treated as missed).
        let tomorrow = today.add(1);
        let mut moved_ids = Vec::with_capacity(today_unfinished.len());
        for (id, _, _) in today_unfinished {
            let mins = self.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.minutes);
            let slot = self.find_slot(tomorrow, mins, true, Some(id));
            if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                t.scheduled = slot;
                moved_ids.push(id);
            }
        }
        self.light = Some(LightSession { day: today, source_task_id: src_id, title, minutes: 30, done: false, moved_ids });
        self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
        true
    }

    /// Turns Light day on for `today`, or turns it back off and restores moved tasks to `today`.
    pub fn toggle_light_day(&mut self, today: Date) -> bool {
        if let Some(l) = self.light.take() {
            if l.day == today {
                let ids: BTreeSet<u64> = l.moved_ids.into_iter().collect();
                for t in &mut self.tasks {
                    if !t.done && !t.dropped && (ids.contains(&t.id) || (ids.is_empty() && (t.id == l.source_task_id || (t.first_scheduled == today && t.scheduled > today)))) {
                        t.scheduled = today;
                    }
                }
                self.light_days_done.retain(|d| *d != today);
                self.tasks.sort_by_key(|t| (t.scheduled, t.category.priority(), t.id));
                return true;
            }
            self.light = Some(l);
        }
        self.activate_light_day(today)
    }

    pub fn toggle_light_session(&mut self, today: Date) -> bool {
        let Some(l) = &mut self.light else { return false };
        if l.day != today {
            return false;
        }
        l.done ^= true;
        if l.done {
            if !self.light_days_done.contains(&today) {
                self.light_days_done.push(today);
            }
        } else {
            self.light_days_done.retain(|d| *d != today);
        }
        true
    }

    pub fn tasks_on(&self, d: Date) -> Vec<&Task> {
        self.tasks.iter().filter(|t| !t.dropped && t.scheduled == d).collect()
    }

    pub fn moved_tasks_on(&self, d: Date) -> Vec<&Task> {
        self.tasks.iter().filter(|t| !t.dropped && t.scheduled == d && t.moved()).collect()
    }

    pub fn at_risk_tasks(&self) -> Vec<&Task> {
        self.tasks.iter().filter(|t| !t.dropped && !t.done && t.at_risk).collect()
    }

    pub fn next_task(&self, today: Date) -> Option<(&Task, bool)> {
        if let Some(l) = &self.light {
            if l.day == today && !l.done {
                if let Some(t) = self.tasks.iter().find(|t| t.id == l.source_task_id) {
                    return Some((t, true));
                }
            }
        }
        self.tasks
            .iter()
            .filter(|t| !t.dropped && !t.done && t.scheduled == today)
            .min_by_key(|t| (t.category.priority(), t.id))
            .map(|t| (t, false))
            .or_else(|| self.tasks.iter().filter(|t| !t.dropped && !t.done && t.scheduled > today).min_by_key(|t| (t.scheduled, t.category.priority(), t.id)).map(|t| (t, false)))
    }

    pub fn is_day_completed(&self, d: Date) -> bool {
        if self.light_days_done.contains(&d) {
            return true;
        }
        if self.light.as_ref().is_some_and(|l| l.day == d && l.done) {
            return true;
        }
        let mut any = false;
        for t in self.tasks.iter().filter(|t| !t.dropped && t.scheduled == d) {
            any = true;
            if !t.done {
                return false;
            }
        }
        any
    }

    pub fn completed_last_7_days(&self, today: Date) -> usize {
        (0..7).filter(|i| self.is_day_completed(today.add(-*i))).count()
    }

    pub fn progress(&self, today: Date) -> Progress {
        let total = self.total_plan_minutes.max(1);
        let completed: u32 = self.tasks.iter().filter(|t| t.kind.is_plan() && t.done && !t.dropped).map(|t| t.original_minutes as u32).sum();
        let scheduled_to_today: u32 = self.tasks.iter().filter(|t| t.kind.is_plan() && t.first_scheduled <= today).map(|t| t.original_minutes as u32).sum();
        Progress {
            bar: (completed as f32 / total as f32).clamp(0.0, 1.0),
            marker: (scheduled_to_today as f32 / total as f32).clamp(0.0, 1.0),
            completed_minutes: completed,
            scheduled_to_today_minutes: scheduled_to_today,
            total_minutes: self.total_plan_minutes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> StudyState {
        let mut s = StudyState::default();
        s.generate();
        s
    }

    #[test]
    fn task_creation_and_75_problems() {
        let s = fresh();
        assert!(s.initialized);
        assert!(s.total_plan_minutes > 0);
        let new_problems: Vec<_> = s.tasks.iter().filter(|t| t.kind == TaskKind::Problem).collect();
        assert_eq!(new_problems.len(), 75, "all 75 sheet problems created");
        assert_eq!(new_problems.iter().find(|t| t.title == "Two Sum").unwrap().minutes, 45);
        assert_eq!(new_problems.iter().find(|t| t.title == "3Sum").unwrap().minutes, 60);
        assert_eq!(new_problems.iter().find(|t| t.title == "Word Ladder").unwrap().minutes, 90);
        assert!(new_problems.iter().any(|t| t.title == "Meeting Rooms II"));

        let resolves: Vec<_> = s.tasks.iter().filter(|t| t.kind == TaskKind::ReSolve && t.scheduled >= Date::new(2027, 7, 26)).collect();
        assert_eq!(resolves.len(), 75, "all 75 re-solves spread over Jul 26 - Aug 31");
        let jan1 = s.tasks_on(Date::new(2027, 1, 1));
        assert_eq!(jan1.len(), 3);
        assert_eq!(jan1.iter().map(|t| t.minutes).sum::<u16>(), 120);
        let jan2 = s.tasks_on(Date::new(2027, 1, 2));
        assert_eq!(jan2.len(), 2, "Saturday 2 Jan has its 2 tasks from the table");
        assert_eq!(jan2.iter().map(|t| t.minutes).sum::<u16>(), 60);
        let jan17 = s.tasks_on(Date::new(2027, 1, 17));
        assert_eq!(jan17.len(), 3);
        assert_eq!(jan17[2].title, "Review mistakes, set up LeetCode");
    }

    #[test]
    fn pull_next_day_shifts_future_tasks_earlier_without_moving_exams() {
        let mut s = fresh();
        let jan1 = Date::new(2027, 1, 1);
        let jan2 = Date::new(2027, 1, 2);
        let jan3 = Date::new(2027, 1, 3);
        // Complete all Jan 1 tasks
        for id in s.tasks_on(jan1).into_iter().map(|t| t.id).collect::<Vec<_>>() {
            s.toggle_task(id);
        }
        let jan2_titles: Vec<String> = s.tasks_on(jan2).into_iter().map(|t| t.title.clone()).collect();
        let jan3_titles: Vec<String> = s.tasks_on(jan3).into_iter().map(|t| t.title.clone()).collect();
        assert!(s.pull_next_day(jan1));
        // Jan 2's tasks are now on Jan 1, and Jan 3's tasks shifted to Jan 2.
        let jan1_unfinished: Vec<String> = s.tasks_on(jan1).into_iter().filter(|t| !t.done).map(|t| t.title.clone()).collect();
        assert_eq!(jan1_unfinished, jan2_titles);
        assert_eq!(s.tasks_on(jan2).into_iter().map(|t| t.title.clone()).collect::<Vec<_>>(), jan3_titles);
        // Exam re-solve tasks never move.
        let mst_day = Date::new(2027, 3, 2);
        assert_eq!(s.tasks_on(mst_day).len(), 1);
        assert_eq!(s.tasks_on(mst_day)[0].kind, TaskKind::ExamReSolve);
    }

    #[test]
    fn one_missed_day_replaces_into_earliest_room() {
        let mut s = fresh();
        let jan1 = Date::new(2027, 1, 1);
        let jan2 = Date::new(2027, 1, 2); // Saturday, 60 min cap (+0 extra), already 0 used -> fits 60 min!
        let jan3 = Date::new(2027, 1, 3); // Sunday, 120 min cap + 60 extra -> fits remaining!
        s.replan(jan2);
        // Jan 1 had 45 + 60 + 15 = 120 min; Jan 2 Sat can take 60 min (or 45+15) with 0 extra, rest goes to Jan 3+
        assert!(s.tasks.iter().all(|t| t.done || t.dropped || t.scheduled >= jan2));
        assert!(s.tasks.iter().any(|t| t.first_scheduled == jan1 && t.scheduled >= jan2));
        let _ = jan3;
    }

    #[test]
    fn missed_week_drops_late_aptitude_and_respects_priority() {
        let mut s = StudyState { initialized: true, ..Default::default() };
        // Put missed tasks > 7 days ago and <= 7 days ago.
        let old = Date::new(2027, 2, 1);
        let today = Date::new(2027, 2, 10); // 9 days later
        s.tasks = vec![
            Task {
                id: 1,
                title: "Aptitude set".into(),
                minutes: 45,
                original_minutes: 45,
                category: Category::Aptitude,
                kind: TaskKind::Aptitude,
                first_scheduled: old,
                scheduled: old,
                done: false,
                dropped: false,
                at_risk: false,
                url: None,
            },
            Task {
                id: 2,
                title: "3Sum".into(),
                minutes: 60,
                original_minutes: 60,
                category: Category::PythonAndProblems,
                kind: TaskKind::Problem,
                first_scheduled: old,
                scheduled: old,
                done: false,
                dropped: false,
                at_risk: false,
                url: None,
            },
        ];
        s.total_plan_minutes = 105;
        s.replan(today);
        assert!(s.tasks[0].dropped, "aptitude set > 7 days late is dropped");
        assert!(!s.tasks[1].dropped, "DSA problem is never dropped");
        assert!(s.tasks[1].scheduled >= today);
        // Dropped task stays in total_plan_minutes and marker numerator.
        assert_eq!(s.progress(today).total_minutes, 105);
        assert_eq!(s.progress(today).scheduled_to_today_minutes, 105);
    }

    #[test]
    fn full_backlog_over_6h_reschedules_next_3_weeks_and_marks_at_risk() {
        let mut s = StudyState { initialized: true, ..Default::default() };
        s.settings.auto_hours = false;
        s.settings.weekday_minutes = 60;
        s.settings.saturday_minutes = 0;
        s.settings.sunday_minutes = 60;
        let today = Date::new(2027, 2, 15);
        let missed = Date::new(2027, 2, 14);
        // 8 hours of missed backlog (> 6h = 360 min)
        for i in 0..8 {
            s.tasks.push(Task {
                id: i + 1,
                title: format!("Missed {i}"),
                minutes: 60,
                original_minutes: 60,
                category: Category::PythonAndProblems,
                kind: TaskKind::Problem,
                first_scheduled: missed,
                scheduled: missed,
                done: false,
                dropped: false,
                at_risk: false,
                url: None,
            });
        }
        // Plus full capacity for the next 3 weeks (21 days)
        for day_off in 0..21 {
            let d = today.add(day_off);
            if d.weekday() != 5 {
                s.tasks.push(Task {
                    id: 100 + day_off as u64,
                    title: format!("Future {day_off}"),
                    minutes: 90,
                    original_minutes: 90,
                    category: Category::Aptitude,
                    kind: TaskKind::Aptitude,
                    first_scheduled: d,
                    scheduled: d,
                    done: false,
                    dropped: false,
                    at_risk: false,
                    url: None,
                });
            }
        }
        s.next_id = 500;
        s.replan(today);
        assert!(s.tasks.iter().any(|t| t.at_risk && t.scheduled > today.add(21)), "overflow pushed past 3 weeks is marked at risk");
        assert!(s.tasks.iter().all(|t| t.scheduled >= today));
    }

    #[test]
    fn light_day_completes_day_without_finishing_original_task() {
        let mut s = fresh();
        let day = Date::new(2027, 1, 18);
        let orig_before = s.tasks_on(day).len();
        assert!(orig_before > 0);
        assert!(s.activate_light_day(day));
        assert!(s.tasks_on(day).is_empty(), "original unfinished tasks moved to backlog");
        let prog_before = s.progress(day).completed_minutes;
        assert!(s.toggle_light_session(day));
        assert!(s.is_day_completed(day));
        assert_eq!(s.completed_last_7_days(day), 1);
        assert_eq!(s.progress(day).completed_minutes, prog_before, "light session does not advance progress bar");
        assert!(s.tasks.iter().all(|t| !t.done));
    }

    #[test]
    fn exam_mode_holds_backlog_until_exams_end() {
        let mut s = fresh();
        let mst_day = Date::new(2027, 3, 2);
        let mst_tasks = s.tasks_on(mst_day);
        assert_eq!(mst_tasks.len(), 1);
        assert_eq!(mst_tasks[0].kind, TaskKind::ExamReSolve);
        assert_eq!(mst_tasks[0].minutes, 30);

        let endsem_day = Date::new(2027, 5, 15);
        let endsem_tasks = s.tasks_on(endsem_day);
        assert_eq!(endsem_tasks.len(), 1);
        assert_eq!(endsem_tasks[0].kind, TaskKind::ExamReSolve);
        assert_eq!(endsem_tasks[0].minutes, 20);

        // Backlog during exams must skip exam dates and wait until after exams end.
        s.replan(Date::new(2027, 5, 12));
        assert!(s.tasks.iter().filter(|t| !t.done && !t.dropped && t.kind != TaskKind::ExamReSolve).all(|t| s.settings.exam_on(t.scheduled).is_none()), "plan & backlog tasks wait until exams end");
    }

    #[test]
    fn progress_bar_ignores_edits_moves_and_custom_tasks() {
        let mut s = fresh();
        let day = Date::new(2027, 1, 1);
        let p0 = s.progress(day);
        let first_id = s.tasks_on(day)[0].id;
        let first_orig = s.tasks_on(day)[0].original_minutes;

        // Add custom task, edit minutes, move task: totals stay identical.
        let custom_id = s.add_task("Extra".into(), 90, day, Category::Project);
        s.toggle_task(custom_id);
        s.edit_task(first_id, "Edited".into(), 120, day.add(5));
        let p1 = s.progress(day);
        assert_eq!(p1.total_minutes, p0.total_minutes);
        assert_eq!(p1.scheduled_to_today_minutes, p0.scheduled_to_today_minutes);
        assert_eq!(p1.completed_minutes, 0, "custom task doesn't move progress bar");

        s.toggle_task(first_id);
        let p2 = s.progress(day);
        assert_eq!(p2.completed_minutes, first_orig as u32, "uses original_minutes");
    }

    #[test]
    fn atomic_save_and_load_never_regenerates_over_progress() {
        let dir = std::env::temp_dir().join(format!("smooth-study-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = StudyState::load(&dir);
        let first_id = s.tasks[0].id;
        s.toggle_task(first_id);
        StudyState::save(&dir, &s).unwrap();

        let loaded = StudyState::load(&dir);
        assert!(loaded.tasks.iter().find(|t| t.id == first_id).unwrap().done);
        assert_eq!(loaded.total_plan_minutes, s.total_plan_minutes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn light_day_can_be_toggled_off_and_restores_tasks() {
        let mut s = fresh();
        let day = Date::new(2027, 1, 1);
        let count = s.tasks_on(day).len();
        assert!(count > 0);
        assert!(s.toggle_light_day(day));
        assert!(s.tasks_on(day).is_empty());
        assert!(s.toggle_light_session(day));
        assert!(s.is_day_completed(day));
        assert!(s.toggle_light_day(day));
        assert!(s.light.is_none());
        assert!(!s.is_day_completed(day));
        assert_eq!(s.tasks_on(day).len(), count);
    }
}
