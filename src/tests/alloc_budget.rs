use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use push_bot_data::features::bots::{bot_row, posting_row, Activity, Bot, BotRow, PostingRow};
use push_bot_data::shared::api::contract::{BotColor, BotKind, PostingWire};
use push_bot_data::shared::utils::time::{Local, Zone};

struct Counting;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        System.realloc(ptr, layout, new_size)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc_zeroed(layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn measure(run: impl FnOnce()) -> (usize, f64) {
    let start = std::time::Instant::now();
    ALLOCS.store(0, Ordering::SeqCst);
    COUNTING.store(true, Ordering::SeqCst);
    run();
    COUNTING.store(false, Ordering::SeqCst);
    (ALLOCS.load(Ordering::SeqCst), start.elapsed().as_secs_f64() * 1000.0)
}

const KST: Zone = Zone::new(540);

fn bot(index: usize, activity: Activity) -> Bot {
    Bot {
        id: format!("b{index}"),
        kind: BotKind::Company,
        name: "토스".into(),
        color: Some(BotColor::Violet),
        posting_id: Some(format!("p{index}")),
        muted: false,
        revision: 3.0,
        last_activity_at: KST.parse("2026-12-03T11:30:00").unwrap(),
        last_preview: "서류 마감이 내일이에요".into(),
        unread: false,
        activity,
        failed: false,
    }
}

fn posting(index: usize) -> PostingWire {
    PostingWire {
        id: format!("p{index}"),
        company: "토스".into(),
        title: "서버 개발자".into(),
        deadline: Some("2026-12-25".into()),
        career_min: 1.0,
        career_max: Some(3.0),
    }
}

#[test]
fn row_conversions_stay_within_six_allocations_per_row() {
    let now: Local = KST.parse("2026-12-03T12:00:00").unwrap();
    let companies: Vec<Bot> = (0..120).map(|i| bot(i, Activity::Idle)).collect();
    let states: Vec<Bot> = vec![
        bot(
            0,
            Activity::Waiting {
                card_title: "이력서를 바꿀까요?".into(),
            },
        ),
        bot(
            1,
            Activity::Working {
                label: "공고 읽는 중".into()
            },
        ),
    ];
    let postings: Vec<PostingWire> = (0..20).map(posting).collect();

    black_box(bot_row("ko", &companies[0], &now));
    black_box(posting_row("ko", &postings[0], KST));

    let mut over: Vec<String> = Vec::new();
    {
        let mut case = |name: &str, rows: usize, (allocs, ms): (usize, f64)| {
            println!(
                "{name:<20} {rows:>5} rows {allocs:>6} allocs {:>7.2} per row {ms:>8.3} ms",
                allocs as f64 / rows as f64
            );
            if allocs > rows * 6 {
                over.push(format!("{name}: {allocs} allocations for {rows} rows"));
            }
        };

        {
            let mut out = Vec::with_capacity(40);
            let measured = measure(|| {
                for bot in &companies[..40] {
                    out.push(bot_row("ko", bot, &now));
                }
            });
            black_box(&out);
            case("list-window", 40, measured);
        }
        {
            let mut out = Vec::with_capacity(120);
            let measured = measure(|| {
                for bot in &companies {
                    out.push(bot_row("ko", bot, &now));
                }
            });
            black_box(&out);
            case("list-eager", 120, measured);
        }
        {
            let mut out: Vec<PostingRow> = Vec::with_capacity(20);
            let measured = measure(|| {
                for posting in &postings {
                    out.push(posting_row("ko", posting, KST));
                }
            });
            black_box(&out);
            case("search-filter", 20, measured);
        }
        {
            let mut out: Vec<BotRow> = Vec::with_capacity(2);
            let measured = measure(|| {
                for bot in &states {
                    out.push(bot_row("ko", bot, &now));
                }
            });
            black_box(&out);
            case("inbox-states", 2, measured);
        }
    }
    assert!(over.is_empty(), "over the six-per-row budget: {}", over.join(", "));
}
