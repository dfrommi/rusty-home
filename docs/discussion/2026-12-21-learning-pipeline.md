PI SESSION (processed)
mode: branch
leaf: 6bf8ef0d
id: 01a273cb-507d-74d3-b588-f16109da2353
started: 2026-12-14T09:03:53.982Z
cwd: /Users/dennis/my/rusty-home
source: /Users/dennis/.pi/agent/sessions/--Users-dennis-my-rusty-home--/2026-12-14T09-03-53-982Z_01a273cb-507d-74d3-b588-f16109da2353.jsonl

USER: This project is my smart-home, written at a time when AI wasn't a thing. A lot got adjusted and optimized over time.
Now my way of working is different. Rather than doing everything myself I consult a AI frequently, to update the smart home, but also to analyse using grafana.
My future perspectives are: 
- less hard if-else limits, more math based with distributions, probabilities etc
- longer-term analysis to detect habits, like when do I usually ventilate (what changes over the year)
- maybe some direct AI integration, that analyses data for me, rather than writing each algorithm myself (with costs in mind)
- I tried hard to be able to restore my home state at any time, just from data. I start wondering if a state machine would sometimes not be better (home is in that state, and that is remembered)

I like the hierarchy of states, where sensor values are aggegated to slightly higher-level states that again get aggregates... until automations hardly have to decide anything anymore.

These were just some thoughts, maybe you have plenty more ideas. I hope my intention got clear. Smart Home should mainly help me making things smart, not forcing me into a second developer job, on top of the one I already have.

If you would design my Smart Home from scratch, how would you do it? Don't go in all the details, just the high-level perspective for now. But be creative in how far we can push its capabilities. I'm sure you have ideas that I just didn't consider

ASSISTANT: I think your intention is very clear. You don't necessarily want a more sophisticated **home automation system**. You want a home that understands increasingly well how to take care of itself and its inhabitants.

And you want its intelligence to grow without its maintenance effort growing at the same rate.

Having looked at your architecture and some of your investigations into heating, comfort and probabilistic state estimation, I actually think you made some remarkably good foundational decisions. In particular, I would absolutely keep your hierarchy of derived states.

But I would change what sits above it, what feeds into it, and how the system improves over time.

# 1. From an automated home to a self-learning home

Most smart homes operate like this:

> Observe → Evaluate rules → Act

Yours already goes further:

> Observe → Understand → Evaluate rules → Act

I would aim for:

> **Observe → Understand → Predict → Decide → Act → Evaluate → Learn**

The last two steps are particularly important. Today, you largely perform them yourself, using Grafana, your domain knowledge, and increasingly AI.

I would make them first-class responsibilities of the smart home.

```text
                    Your intentions
                  preferences, goals
                          │
                          ▼
 Sensors ──► Understanding ──► Prediction ──► Decision ──► Action
                  ▲                ▲              ▲          │
                  │                │              │          │
                  └────────────────┴──────────────┴──────────┘
                                Learning
                                   │
                            Long-term memory
```

The home should gradually become better at living with you.

# 2. A world model rather than a collection of states

Your hierarchy of states is exactly the direction I would pursue. I would extend it into something I would call a **world model**.

It represents everything the home knows, believes, remembers and expects.

| Level | Examples |
|---|---|
| Observations | Temperature, motion, window opened |
| Physical conditions | Absolute humidity, stored heat, solar gain |
| Situations | Ventilating, cooking, working, going to bed |
| Human conditions | Probably cold, concentrating, resting |
| Intentions | Likely to leave soon, preparing to sleep |
| Predictions | Office will overheat, ventilation likely soon |
| Needs | More warmth, fresh air, quiet, darkness |

Each level uses information from the levels below it.

But unlike a conventional state hierarchy, many of these values would carry uncertainty.

For example, the following are illustrative:

```yaml
office:
  occupied: 96%
  activity:
    working: 78%
    leisure: 18%
    other: 4%

  thermal_comfort:
    too_cold: 35%
    comfortable: 63%
    too_warm: 2%

  expected_remaining_occupancy:
    median: 85 minutes
    range_80_percent: 20–160 minutes

  ventilation:
    probability_next_15_minutes: 42%
```

An automation shouldn't have to know how any of these were determined.

And importantly, **not everything needs to become probabilistic**. A window contact is a perfectly good binary observation. A physical equation is a perfectly good model. Use uncertainty where uncertainty actually exists.

I would also distinguish between a probability, the reliability of its estimate, and missing information. They are different things.

# 3. Give the home a memory

I think this is one of your biggest opportunities.

Your current architecture puts considerable effort into deriving the present from historical observations. That is valuable, but I wouldn't make it a universal requirement.

Humans don't reconstruct their entire lives every morning to determine what they are currently doing.

I would give the home several kinds of memory.

| Memory | Purpose | Example |
|---|---|---|
| Sensory | Raw observations | Temperature measurements |
| Working | What is happening now | Currently ventilating |
| Episodic | What happened | Yesterday's morning ventilation |
| Semantic | What has been learned | Winter ventilation usually lasts six minutes |
| Preference | What you like | Warm bedroom when going to bed |
| Decision | Why something happened | Heating postponed because ventilation was expected |

### State machines absolutely have a place

Especially for situations that have a lifecycle.

```text
Normal
  ↓
Preparing for ventilation
  ↓
Ventilating
  ↓
Recovering
  ↓
Normal
```

Other examples:

- Preparing to leave → Away → Returning
- Awake → Preparing for bed → Sleeping → Waking
- Showering → Moisture removal → Dry
- Heating up → Maintaining → Coasting

A state machine can remember when something started, what caused it, what has already been done and what should happen next.

I would use many small, independent state machines rather than one enormous state machine representing the entire apartment.

And I would separate two requirements:

- **Recoverability:** The home must survive a restart and continue correctly.
- **Reproducibility:** You should be able to investigate what happened historically.

You can achieve both by persisting meaningful transitions, decisions, model versions and periodic snapshots. You don't necessarily need to reconstruct everything from raw sensor data.

I would keep replay as an extremely valuable development and analysis capability, but release individual components from the obligation to be completely reconstructible from sensors alone.

# 4. Think in episodes, not just time series

This might be the single most valuable addition to your existing system.

Grafana is great at answering questions about measurements over time. But many of the interesting questions about your life are about **events and experiences**.

Imagine the home continuously producing structured episodes:

```yaml
episode: ventilation
started: 2026-01-15 07:43
duration: 7 minutes
rooms:
  - bedroom
  - living_room

context:
  minutes_since_waking: 12
  outside_temperature: 3.2
  previous_activity: sleeping

outcome:
  humidity_reduction: 1.8 g/m³
  temperature_loss: 1.4 °C
  recovery_time: 28 minutes
```

Now imagine thousands of these episodes, automatically collected over years.

Suddenly, you can ask questions like:

- How does my ventilation behavior change throughout the year?
- Do I ventilate according to the clock or relative to waking up?
- Which combination of windows produces the best moisture removal?
- How much longer does recovery take on cloudy days?
- At what point does further ventilation provide little benefit?
- Has my behavior changed since last winter?
- Do I manually increase heating more often after certain kinds of ventilation?

And you're no longer starting every investigation with a pile of raw time series.

You have a **structured history of life in your apartment**.

This would also make AI-assisted analysis dramatically easier and cheaper.

# 5. Make the home predictive

Most automation is reactive. Even sophisticated automation often waits until something undesirable has already happened.

I would make forecasting a fundamental capability, just like calculating current states.

For many important states, I would want to ask:

```text
What is the current situation?
What will it probably be in 15 minutes?
What will it probably be in two hours?
What happens if we do nothing?
What happens if we intervene?
```

The last two questions are where things become particularly interesting.

### Heating

Instead of:

> The office is too cold. Increase heating.

The home might reason:

> The office is becoming slightly uncomfortable. However, the radiator still contains significant heat, sunshine is expected, and you are likely to ventilate soon. Wait another five minutes.

### Summer cooling

Your apartment has particularly interesting characteristics here: strong southern solar gain, limited external shading and heat accumulation across multiple days.

Imagine:

> Tomorrow will be hot, and tonight is the last good opportunity to remove stored heat. Ventilating between 05:30 and 07:00 will probably have a greater effect on tomorrow afternoon's comfort than ventilating now.

### Bedtime

> You normally go to bed within 25 minutes of finishing this activity. Start preparing the bedroom, but avoid heating it for the entire night.

### Moisture

> The bedroom is currently fine, but the predicted overnight conditions create an elevated condensation risk. A short ventilation now could prevent it.

The home becomes proactive without necessarily becoming more intrusive.

# 6. Replace rules with goals where possible

I would gradually move away from describing **what the home should do** towards describing **what the home should achieve**.

For example:

```yaml
goals:
  - Keep occupied places comfortable
  - Minimize unnecessary heating expenditure
  - Prevent moisture damage
  - Preserve sleep quality
  - Avoid unnecessary interruptions
  - Respect manual decisions
```

These goals can conflict.

Heating improves comfort but costs money. Ventilation removes moisture but loses heat. A dehumidifier removes moisture but creates noise. Cooling improves comfort but consumes electricity.

Rather than resolving all those conflicts through increasingly complex priority rules, I would let the system compare possible actions and their expected consequences.

| Possible action | Comfort | Cost | Moisture | Disturbance |
|---|---|---|---|---|
| Do nothing | − | ++ | − | ++ |
| Increase heating | ++ | −− | + | ++ |
| Suggest ventilation | − | − | ++ | − |
| Run dehumidifier | + | − | ++ | −− |

This is essentially **decision theory** and, for suitable physical systems, **model predictive control**.

You don't need to implement a universal mathematical optimizer for everything. Start with a few decisions where the trade-offs actually matter.

I would distinguish between:

- **Hard constraints:** Things the home must never violate.
- **Soft goals:** Things the home should optimize.
- **Preferences:** Things the home learns about you.
- **Intentions:** Things you explicitly request.

For example, preventing moisture damage shouldn't simply be a small negative score that can be outweighed by saving enough heating costs.

And your explicit request shouldn't lose to a prediction of what you usually want.

# 7. Let the home learn your preferences from your behavior

This is where I think a lot of untapped potential lies.

Every time you manually intervene, you potentially provide information.

- You turn a light back on after automation turned it off.
- You increase the heating despite the calculated comfort being good.
- You postpone a ventilation reminder.
- You move the air conditioner into another room.
- You turn off the dehumidifier shortly after starting it.

Today, these are primarily commands.

I would also treat them as **potential feedback**.

For example:

> On 8 of the last 12 comparable evenings, you increased the temperature while sitting in the living room, despite the room being at its nominal target.

That is a reason to investigate whether the comfort model is missing something. Perhaps radiant warmth, outside wall temperature, time of day or inactivity.

Not necessarily a reason to blindly increase the target.

The system should distinguish between:

- What you usually do.
- What you prefer.
- What you tolerate.
- What you do because the automation is inadequate.

Learning habits is not the same as learning preferences.

### Occasionally ask a really good question

Instead of requiring you to maintain dozens of configuration parameters, the home might occasionally ask:

> I've noticed that you frequently increase heating in the living room on cold evenings, but not during the day. Would you prefer a warmer evening profile?

One well-chosen question could be worth more than months of ambiguous sensor data.

This is known as **active learning**.

And I would give the home a very limited budget for interrupting you.

# 8. Give AI a different role than the other algorithms

I would absolutely integrate AI, but probably not in the way most AI smart-home products currently do.

I wouldn't put an LLM in the main automation loop.

I would give the home three different kinds of intelligence.

| Intelligence | Responsibility | Frequency |
|---|---|---|
| Deterministic | Device control, constraints, state machines, physics | Continuously |
| Statistical | Prediction, classification, anomaly detection, learning | Seconds to days |
| Generative AI | Investigation, interpretation, hypothesis generation, explanation | On demand or periodically |

The first two should cover almost everything that happens during normal operation.

The third should make the system easier to improve and live with.

## An AI home analyst

Imagine a background agent that runs once a week.

It has access to:

- Structured episodes.
- Historical measurements.
- Predictions and their errors.
- Automation decisions.
- Manual interventions.
- Previous investigations.
- Your apartment documentation.
- Your stated preferences.

Its job is not to produce a generic weekly report.

Its job is to **find things worth your attention**.

For example:

> **Potential heating issue**
>
> During the last three weeks, the bedroom has taken significantly longer to recover after ventilation than during comparable conditions last winter.
>
> The difference appears to be concentrated between 06:00 and 08:00. Other rooms do not show the same pattern.
>
> Possible explanations include a change in building heating behavior or reduced radiator performance. I recommend investigating the inlet temperature during these periods.

Or:

> **Potential improvement**
>
> Your bathroom dehumidifier regularly continues running after the moisture removal rate has fallen substantially. A different stopping criterion may reduce runtime without materially affecting drying.
>
> I can evaluate this against the last 60 shower episodes.

Or simply:

> Nothing worth your attention this week.

That last response is important.

### Keep AI costs low

I would let conventional software perform the expensive data processing:

- Aggregate measurements.
- Detect anomalies.
- Calculate distributions.
- Compare comparable periods.
- Identify changes.
- Rank interesting findings.

Only send the interesting findings and relevant evidence to an LLM.

The LLM can request additional data when necessary.

A million measurements might result in three interesting questions, and only those three require AI reasoning.

I would keep personal data local by default and make external AI access explicit and limited.

# 9. Build a home that can experiment

This is probably the most ambitious part of my vision.

You have already invested heavily in historical reconstruction. I would turn that into a **laboratory for improving the home**.

Imagine asking:

> Would it be better to restart heating more gently after ventilation?

The system could:

1. Identify comparable historical ventilation episodes.
2. Determine how the current approach performed.
3. Develop a candidate strategy.
4. Evaluate it against historical inputs.
5. Run it alongside the current automation without controlling anything.
6. Compare predictions and decisions.
7. With your approval, conduct a limited live experiment.
8. Evaluate whether the change actually improved anything.

An important distinction: replaying history tells you what a different automation *would have decided*. It cannot, on its own, tell you how the physical apartment would have responded to those different decisions.

For that, you need a predictive physical model or a controlled real-world experiment.

Over time, you could build something approaching a **digital twin of your apartment**.

Not a detailed engineering simulation. A practical model that learns enough about each room, radiator, window, weather condition and your behavior to evaluate alternatives.

And the home could start identifying its own weaknesses:

> I cannot reliably predict office heating because the same valve opening produces highly variable results. An additional inlet temperature sensor might substantially improve predictions.

Instead of you having to discover every missing piece yourself.

# 10. Some capabilities I would love to explore

A few less conventional ideas.

### A home that understands opportunities

Rather than constantly reacting to problems, it identifies temporary opportunities.

- Cheap or effective cooling opportunities.
- Particularly good ventilation conditions.
- Upcoming periods when noisy devices won't disturb you.
- Opportunities to use solar warmth.
- The last chance to cool the apartment before a heat wave.

### A home that understands the cost of bothering you

Notifications should have a cost.

The home learns which messages are actionable, which you ignore, and which can wait.

It might decide to combine three low-priority suggestions into one message when you're already interacting with it.

Sometimes the smartest action is silence.

### A home that detects gradual degradation

Not just broken devices.

- A radiator becoming less effective.
- A humidity sensor slowly drifting.
- A battery discharging unusually quickly.
- A room losing heat faster than before.
- Ventilation becoming less effective under comparable conditions.
- A device reporting plausible but suspiciously repetitive measurements.

### A home that knows when it doesn't know

This is surprisingly powerful.

> I normally predict bedroom recovery within a reasonable margin, but today's conditions are outside my experience. I will use the conservative strategy.

Uncertainty should influence how aggressively the home acts.

### A home that remembers your explanations

You tell it once:

> I don't mind a cold bedroom while sleeping. I just hate getting into a cold bed.

That becomes a durable preference, with its source and context, rather than a comment buried somewhere in Rust code.

Or:

> I'm working from home unusually late this week. Don't learn this as my normal routine.

### A home with a natural-language flight recorder

You should be able to ask:

- Why did you heat the office yesterday at 06:30?
- Why didn't you remind me to ventilate?
- What has changed about my heating consumption?
- Which automations do I override most frequently?
- What assumptions do you currently make about me?
- Which sensors would provide the most additional value?
- What would you do differently if heating were twice as expensive?

And receive answers grounded in recorded decisions and measurements, not plausible stories generated after the fact.

I would consider this part of the core user interface, not a debugging feature.

# 11. What the technical architecture would look like

I would still happily build the core in Rust.

I would also resist the temptation to turn this into a distributed AI platform with dozens of services. It's an apartment, not a technology company.

Conceptually, I would organize it like this:

```text
┌──────────────────────────────────────────────────────────┐
│                       Interaction                        │
│          HomeKit · Remotes · Conversation · AI           │
├──────────────────────────────────────────────────────────┤
│                  Intentions & Preferences                │
│            Goals · Constraints · Personal habits         │
├──────────────────────────────────────────────────────────┤
│                     Decision Making                      │
│        Rules · Planning · Optimization · Arbitration     │
├──────────────────────────────────────────────────────────┤
│                       Prediction                         │
│          Physical models · Behavior · Forecasts          │
├──────────────────────────────────────────────────────────┤
│                       World Model                        │
│       Derived states · Beliefs · Situations · Needs      │
├──────────────────────────────────────────────────────────┤
│                  Observations & Actions                  │
│          Sensors · Devices · Commands · Adapters         │
└──────────────────────────────────────────────────────────┘

        ┌─────────────────┐    ┌─────────────────────┐
        │     Memory      │    │      Learning       │
        │                 │    │                     │
        │ Measurements    │◄──►│ Statistical models  │
        │ Episodes        │    │ Simulation          │
        │ Decisions       │    │ Experiments         │
        │ Preferences     │    │ AI investigations   │
        └─────────────────┘    └─────────────────────┘
```

Memory and learning are cross-cutting capabilities available to the entire system.

I would probably allow a separate analytical environment, potentially Python, for experimentation and model fitting. But I wouldn't require it for normal operation.

The home should remain fully functional if the internet goes down, the AI budget runs out, or a statistical model fails.

And I would aim for reusable capabilities rather than individual algorithms for every use case.

For example:

- A reusable way to learn seasonal distributions.
- A reusable way to recognize episodes.
- A reusable way to estimate the remaining duration of an activity.
- A reusable way to evaluate prediction quality.
- A reusable way to detect behavioral changes.
- A reusable way to compare automation strategies.

You shouldn't have to become a statistician every time you want to make a light slightly smarter.

# 12. What I would actually change first in your project

Interestingly, despite everything above, **I would not start with a rewrite.**

Your existing architecture already has several of the hardest foundations:

- Separation between observations, derived states and automation.
- Historical measurements.
- Time-shifted calculation.
- Physical models.
- Device abstractions.
- Explicit user requests.
- Extensive observability.

I would build on those foundations in this order.

| Phase | Addition | Benefit |
|---|---|---|
| 1 | Episode detection and storage | Understand what happens in the home |
| 2 | Decision and outcome history | Understand why it happens and whether it works |
| 3 | Long-term statistical learning | Learn habits, seasonality and changes |
| 4 | Persistent situations and state machines | Simplify temporal reasoning |
| 5 | AI-assisted investigations | Reduce your analysis workload |
| 6 | Prediction and goal-based decisions | Improve actual automation |
| 7 | Automated evaluation and experimentation | Reduce your development workload |

I would use **ventilation as the first complete vertical slice**.

It touches almost everything interesting about your home:

- Human behavior.
- Seasonal patterns.
- Physical processes.
- Heating.
- Moisture.
- Comfort.
- Prediction.
- State transitions.
- Notifications.
- Measurable outcomes.

You could learn an enormous amount about the right architecture from that one use case without redesigning the entire system.

---

# My overarching design principle

There is one danger in everything I've described.

You could easily spend the next ten years building a sophisticated framework for making your smart home smarter, thereby creating exactly the second developer job you want to avoid.

So I would introduce one additional optimization goal, above almost everything else:

**Minimize the amount of attention the home requires from its owner.**

That includes:

- Time spent configuring it.
- Time spent investigating strange behavior.
- Time spent maintaining algorithms.
- Time spent correcting automation.
- Time spent interpreting notifications.
- Time spent developing new capabilities.

Every architectural addition should eventually pay for itself against one of these costs.

My ideal end state is that your interaction with the project changes from:

> I need to figure out how to calculate a better heating target, implement it, instrument it, and spend three weeks looking at Grafana.

To:

> I'm still a little uncomfortable on the couch during cold evenings. Can you investigate that and try to improve it without significantly increasing heating costs?

And the home already has the memory, models, analytical tools, experimental capabilities and understanding of your preferences to do most of that work.

**You remain the person who decides what a good home feels like. You no longer have to be the person who figures out every detail of how to achieve it.**

USER: That sounds absolutely amazing, but frankly also too good to be true. 
So if I got that right:
- I would free-text write down preferences and corrections, for example from my phone
- A scheduled job would analyse these things and try to derive necessary adjustments
- It would also approach me to clarify open points and questions
- Rules will be created or updated, instead of AI running every minute in a loop

We could also consider having a tiny AI task every - let's say - 15 minutes, or a System1 Model more often, as it's fast and cheap, but at the end also only text classification.
Please keep your answer short

ASSISTANT: Yes, exactly. I would separate the intelligence into three layers:

| Layer | Frequency | Responsibility |
|---|---|---|
| **Reflexes** | Milliseconds–seconds | Deterministic calculations, statistical models, device control |
| **Intuition** | Every few minutes or event-driven | Lightweight AI classification, situation recognition, detecting unusual circumstances |
| **Reflection** | Daily, weekly or on demand | Deeper AI reasoning, learning preferences, investigating problems, proposing improvements |

For example, you write from your phone:

> I felt cold again yesterday evening on the couch, even though the temperature looked fine.

The system would:

1. Record your feedback with its temporal context.
2. Investigate historical measurements and similar feedback.
3. Identify possible explanations.
4. Ask a clarification if necessary.
5. Propose a change to a preference, model parameter or rule.
6. Evaluate whether the change actually helps.

The important distinction is that **AI doesn't necessarily execute the intelligence. It helps develop and maintain the intelligence that executes locally.**

I would even distinguish between changes it can make autonomously:

- **Preferences:** Adjust within agreed boundaries.
- **Model parameters:** Adjust after validation.
- **New rules or code:** Require your approval, at least initially.

As for a small System 1 model: absolutely worth exploring. Although I would prefer event-driven invocation over a fixed interval. And for numerical sensor data, conventional machine learning may be cheaper and more reliable than an LLM.

What makes this realistic is that we don't need AI to be consistently correct. We need an architecture that can **test its hypotheses, measure its mistakes and revert unsuccessful changes.**

USER: Explain how the first step in rusty-home will look like, with some code structure.
Keep your answers in moderate length from now on, unless I ask you to explain in greater detail.

ASSISTANT: I would start with **episodic memory**, using ventilation as our first use case. No AI, no machine learning, no changes to existing automation yet.

The first objective is to give rusty-home a structured understanding of **what happened**, rather than just what *is happening*.

## 1. A new context: `episode`

Alongside your existing contexts:

```text
app/src/
├── device_state/
├── home_state/
├── automation/
├── command/
├── trigger/
└── episode/                  ← New
    ├── mod.rs
    ├── service.rs
    ├── domain/
    │   ├── mod.rs
    │   └── ventilation.rs
    └── adapter/
        └── db/
```

It consumes existing state information and persists its own results in SQLite.

```text
DeviceState ──► HomeState ──► Automation
                    │
                    ▼
                 Episode
                    │
                    ▼
                  SQLite
```

Initially, nothing depends on `Episode`. We can develop it without affecting how your apartment behaves.

## 2. What is an episode?

An episode describes a meaningful occurrence with a beginning, an end, context and potentially an outcome.

Illustrative Rust:

```rust
pub struct Episode<T> {
    pub id: EpisodeId,
    pub started_at: DateTime,
    pub ended_at: DateTime,
    pub details: T,
}
```

For ventilation:

```rust
pub struct VentilationEpisode {
    pub rooms: HashSet<RoomWithWindow>,
    pub outside_temperature: Option<Temperature>,
    pub room_conditions: HashMap<RoomWithWindow, RoomConditions>,
}

pub struct RoomConditions {
    pub temperature_before: Option<Temperature>,
    pub temperature_after: Option<Temperature>,
    pub absolute_humidity_before: Option<AbsoluteHumidity>,
    pub absolute_humidity_after: Option<AbsoluteHumidity>,
}
```

These are domain objects, not generic collections of key-value pairs. Rust still gives us type safety.

Later, we might introduce:

```rust
pub enum EpisodeDetails {
    Ventilation(VentilationEpisode),
    Shower(ShowerEpisode),
    Sleep(SleepEpisode),
    HeatingRecovery(HeatingRecoveryEpisode),
    ManualIntervention(ManualInterventionEpisode),
}
```

But I wouldn't build that abstraction until we have a second use case.

## 3. Detecting episodes

You already have `Ventilation::Room` and `Ventilation::AcrossAllRooms` in `app/src/home_state/items/ventilation.rs`.

However, an episode introduces a slightly different concern.

Imagine:

```text
07:30:00  Bedroom window opens
07:30:15  Living room window opens
07:35:00  Bedroom window closes
07:35:30  Living room window closes
07:36:00  Kitchen window opens
07:38:00  Kitchen window closes
```

Is that one ventilation episode or two? Probably one, depending on how you ventilate.

This is where I'd introduce our first small state machine.

```rust
pub enum VentilationSession {
    Idle,
    Active {
        started_at: DateTime,
        rooms: HashSet<RoomWithWindow>,
    },
    PossiblyFinished {
        started_at: DateTime,
        last_closed_at: DateTime,
        rooms: HashSet<RoomWithWindow>,
    },
}
```

```text
             Window opens
    Idle ──────────────────► Active
      ▲                        │ ▲
      │                        │ │ Window reopens
      │     All windows closed │ │
      │                        ▼ │
      └──────────────── PossiblyFinished
          Grace period elapsed
```

The state machine consumes timestamped observations. It doesn't access the database or the system clock directly.

```rust
impl VentilationSession {
    pub fn update(
        &mut self,
        observation: VentilationObservation,
    ) -> Option<Episode<VentilationEpisode>> {
        // ...
    }
}
```

That makes it easy to test and replay. The grace period is initially a configurable heuristic. Later, we could learn it from historical behavior.

## 4. Historical reconstruction from day one

This is where your existing architecture gives us an advantage.

I wouldn't want to wait another year before discovering seasonal patterns.

We already have historical window measurements in SQLite, subject to their coverage and quality. We can feed them through the same detection logic we use for live operation.

```text
Historical device data ──┐
                         ├──► Episode detector ──► Episode storage
Live observations ───────┘
```

This also allows us to improve episode detection later and regenerate historical episodes.

I would persist the active session for restart recovery and version the detection logic so we know how historical episodes were produced.

## 5. What we gain immediately

Once episodes exist, we can expose a simple query API:

```rust
let episodes = episode_client
    .ventilations(t!(90 days ago), t!(now))
    .await?;
```

And start answering questions without repeatedly implementing complex time-series analysis.

For example, a hypothetical result:

| Measurement | Winter | Summer |
|---|---:|---:|
| Ventilations per day | 3.2 | 5.1 |
| Median duration | 6 min | 28 min |
| First ventilation | 07:42 | 06:35 |
| Median temperature loss | 1.8 °C | 0.4 °C |
| Median moisture reduction | 1.2 g/m³ | 0.3 g/m³ |

This is also excellent input for an AI investigator. Instead of asking it to reconstruct ventilation from thousands of individual window measurements, we can give it a few hundred meaningful episodes.

## 6. What comes next?

I envision three consecutive capabilities:

```text
Episode
    What happened?
        │
        ▼
Learning
    What usually happens?
        │
        ▼
Prediction
    What will probably happen?
```

Eventually, your existing home-state hierarchy could consume learned knowledge:

```rust
pub enum VentilationPrediction {
    ProbabilityWithin15Minutes,
    ExpectedDuration,
    ExpectedMoistureReduction,
    ExpectedTemperatureLoss,
}
```

And your heating automation could benefit from it without knowing anything about episode detection or statistical learning.

---

**One architectural principle I would establish from the beginning:** distinguish between *observations*, *interpretations* and *learned knowledge*.

- A window opened at 07:30 — observation.
- You ventilated for eight minutes — interpretation.
- You usually ventilate shortly after waking up — learned knowledge.

Each can evolve independently. And that distinction will become particularly valuable once AI starts contributing interpretations and hypotheses of its own.

USER: Some things have changed since we last talked about it, esp. in the direction of analysis.
Re-check this plan, then we can think about the next steps.

ASSISTANT: I've reviewed the recent changes, especially the home-state persistence, the series catalog, the Parquet export, and your new `analyze-home-data` skill.

**I would keep the vision, but significantly change the implementation plan.** In fact, I think you've already built a better foundation for it than the one I originally proposed.

## 1. What has changed

| Capability | Previous plan | Current situation |
|---|---|---|
| Historical device states | Available | Available |
| Historical derived states | Reconstruct through replay | Persisted in SQLite |
| Historical analysis | Largely Grafana-based | Parquet + DuckDB |
| Data discovery | Inspect Rust implementation | Series catalog |
| AI-assisted analysis | Future capability | Established workflow |
| Cross-ventilation detection | To be developed | Already implemented |
| Episode detection | Dedicated Rust context | Still open |

The most significant change is that **historical analysis has become independent of the application runtime.**

That opens up a considerably simpler architecture.

## 2. I would no longer start with an `episode` context

Previously, I proposed:

```text
DeviceState → HomeState → Episode → SQLite
                              ↓
                           Learning
```

Now I would propose two separate paths:

```text
                 Online (Rust)

DeviceState → HomeState → Automation
     │             │
     └──────┬──────┘
            ▼
          SQLite
            │
 ───────────┼───────────────────────────
            ▼
          Parquet
            │
          DuckDB
            │
         Episodes
            │
     Statistical analysis
            │
     Insights & learned models

                Offline (Analysis)
```

Episodes don't necessarily need to be persisted application entities anymore. They can initially be **reusable analytical views over historical data**.

Your Parquet export already provides `timestamp` and `next_timestamp`. This makes interval-based analysis particularly convenient.

## 3. Episodes as analytical building blocks

I would consider a structure like:

```text
analysis/
├── episodes/
│   ├── ventilation.sql
│   ├── heating_recovery.sql
│   ├── shower.sql
│   └── sleep.sql
├── features/
│   ├── weather.sql
│   └── occupancy.sql
└── models/
    └── ventilation.py
```

Not all of this at once, of course.

For ventilation, the first analytical view might expose:

```text
ventilation_episodes
├── started_at
├── ended_at
├── duration
├── rooms
├── cross_ventilation_duration
├── outside_temperature
├── minutes_since_waking
└── ...
```

An AI agent could then use these views directly:

```sql
SELECT
    month(started_at) AS month,
    median(duration) AS typical_duration,
    count(*) AS occurrences
FROM ventilation_episodes
GROUP BY month
ORDER BY month;
```

The advantage is that every investigation can build on previous investigations. We don't have to rediscover how to identify ventilation every time.

We can also experiment with different episode definitions without application deployments, database migrations or rebuilding historical application state.

## 4. Separate the three kinds of intelligence

I would now make a stronger distinction between these responsibilities:

| Layer | Technology | Purpose |
|---|---|---|
| Operational intelligence | Rust | Understand and control the home now |
| Analytical intelligence | DuckDB, Python | Understand historical behavior and learn patterns |
| Investigative intelligence | AI agent | Ask questions, interpret findings, develop improvements |

The important part is how knowledge flows back into Rust.

For example, an offline analysis could determine a seasonal distribution of your ventilation behavior. Rust would consume the resulting model, not perform the historical analysis itself.

```text
Historical ventilation episodes
              ↓
      Offline model fitting
              ↓
     Learned parameters
              ↓
     Rust HomeStateProvider
              ↓
  Probability of ventilation
     within the next 15 min
              ↓
       Heating automation
```

The application remains relatively simple, deterministic and cheap to operate.

## 5. What I would retain from the original plan

**State machines still make sense**, but only when the operational system actually needs memory.

For example:

- Remembering that a heating recovery is in progress.
- Remembering that a ventilation reminder has already been acknowledged.
- Managing a multi-stage moisture removal process.

I wouldn't introduce a state machine solely because we want to analyze historical episodes.

Similarly, I would retain the distinction between observations, interpretations and learned knowledge. Your new architecture makes that distinction easier to implement.

One limitation remains: historical home-state records represent what the application calculated at the time, including the logic and assumptions of that version. They aren't necessarily physical ground truth. Historical gaps and the lower timestamp precision of backfilled data also need consideration.

## 6. The bigger opportunity: cumulative analytical knowledge

I think this deserves more attention than in my previous proposal.

You now have a skill that teaches an AI agent **how to access and analyze your data**.

The next opportunity is to let it accumulate reusable analytical knowledge:

- How to identify meaningful episodes.
- How to calculate comparable conditions.
- Which measurements are reliable.
- Which hypotheses have already been investigated.
- Which statistical models have proven useful.
- Which questions remain unanswered.

That way, the tenth investigation becomes easier because of the previous nine.

This directly addresses your desire to avoid a second developer job.

## 7. My revised roadmap

| Phase | Capability | Status |
|---|---|---|
| 1 | Persistent historical world model | ✅ Foundation exists |
| 2 | AI-accessible analytical environment | ✅ Foundation exists |
| 3 | Reusable analytical building blocks and episodes | **Next** |
| 4 | Statistical learning and behavioral models | |
| 5 | Integration of learned models into Rust | |
| 6 | Decision and outcome evaluation | |
| 7 | Proactive AI investigations | |
| 8 | Supervised self-improvement | |

I would still choose ventilation as our first complete example.

However, before implementing anything, I would explore one fundamental architectural question:

**How do we turn the results of an ad hoc AI-assisted investigation into a permanent, reusable capability of the smart home?**

That is now the missing link between your increasingly powerful analysis environment and your operational Rust application. And I suspect getting that link right will eliminate quite a lot of application code we would otherwise have written.

USER: What do you suggest?

ASSISTANT: I would introduce a **learning pipeline**, but keep it deliberately lightweight. The central idea is that an investigation can gradually mature into a permanent capability without requiring us to redesign or rewrite it at each step.

## 1. Four stages of maturity

Not every interesting finding deserves a permanent place in rusty-home.

| Stage | Example | Result |
|---|---|---|
| **Explore** | When do I usually ventilate? | Ad hoc AI investigation |
| **Understand** | How does ventilation depend on season and waking time? | Reusable analytical code |
| **Learn** | How likely am I to ventilate in the next 15 minutes? | Trained statistical model |
| **Apply** | Should heating wait because ventilation is likely? | Operational Rust integration |

Many investigations will stop at the first or second stage. That's perfectly fine.

Only promote something to the next stage when it provides additional value.

## 2. Give analysis a permanent home

I would introduce an `analysis/` directory alongside `app/` and `lib/`.

```text
rusty-home/
├── app/
├── lib/
├── analysis/
│   ├── pyproject.toml
│   ├── episodes/
│   │   ├── ventilation.sql
│   │   └── sleep.sql
│   ├── models/
│   │   └── ventilation/
│   │       ├── train.py
│   │       └── evaluate.py
│   └── investigations/
│       └── ventilation_habits.md
├── docs/
└── scripts/
```

I would use:

- **DuckDB SQL** for data preparation, episodes and aggregation.
- **Python** for statistical analysis, visualization and model fitting.
- **Rust** for operational calculations and decisions.
- **Markdown** for findings, assumptions and unresolved questions.

No additional database, permanently running service or machine-learning infrastructure for now.

The data itself stays outside the repository.

## 3. The bridge: model artifacts

This is the most important design decision.

Rather than integrating Python into rusty-home or translating an entire analysis into Rust, I would introduce **model artifacts**.

An offline learning process produces a small, versioned file containing what it has learned.

For example, a hypothetical ventilation duration model:

```json
{
  "model": "ventilation_duration",
  "version": 1,
  "trained_until": "2026-12-01",
  "observations": 842,
  "distribution": "log_normal",
  "parameters": {
    "intercept": 1.72,
    "outside_temperature": 0.045,
    "cross_ventilation": -0.31
  }
}
```

The numbers are illustrative. The actual model would depend on the investigation.

Rust loads this artifact and evaluates it locally.

```rust
pub struct VentilationDurationModel {
    pub intercept: f64,
    pub outside_temperature: f64,
    pub cross_ventilation: f64,
}
```

Your home-state hierarchy could then expose:

```rust
pub enum VentilationPrediction {
    ExpectedDuration,
    ExpectedRemainingDuration,
    ProbabilityWithin15Minutes,
}
```

These predictions may require different models, but the consumer doesn't need to know that.

The automation remains simple.

**Python learns. Rust applies. AI develops and investigates.**

## 4. Learning should become repeatable

Once an investigation produces something useful, I wouldn't want you to ask an AI every month to repeat it.

Instead, training becomes an ordinary scheduled operation:

```text
                    Weekly
                      │
                      ▼
            Export historical data
                      │
                      ▼
              Prepare episodes
                      │
                      ▼
               Retrain model
                      │
                      ▼
           Evaluate against baseline
                      │
              ┌───────┴────────┐
           Improved          Worse
              │                │
        Candidate model    Keep existing
```

Initially, you approve new models manually.

Eventually, sufficiently well-understood models could update automatically within predefined limits.

Importantly, **retraining doesn't require an LLM**. Once the algorithm exists, retraining is conventional computation.

## 5. AI maintains the learning process

This is where I see your existing `analyze-home-data` skill evolving.

Today, an investigation might end with:

> Your ventilation duration appears strongly correlated with outside temperature.

In the future, the agent should also consider:

- Is this finding already represented in an existing model?
- Would this analysis be useful again?
- Should we extract a reusable episode definition?
- Can we quantify the predictive value?
- Has an existing model become less accurate?
- Would collecting additional information help?

The AI is effectively a part-time data scientist for your apartment.

It doesn't need to run continuously. It can be invoked by you, on a schedule, or when conventional statistical checks detect something unusual.

## 6. One additional capability I would prioritize: model evaluation

I would record predictions as ordinary home states wherever practical.

Your new home-state persistence makes this particularly attractive.

For example:

```text
07:00  Probability of ventilation within 15 min: 72%
07:05  Probability of ventilation within 15 min: 81%
07:09  Ventilation started
```

Later, we can evaluate thousands of such predictions.

- When the model says 70%, does ventilation actually occur about 70% of the time?
- Is it better than simply using the time of day?
- Does accuracy deteriorate during summer?
- Have your habits changed?

This closes the learning loop without introducing another major infrastructure component.

We should separately evaluate whether acting on those predictions actually improves comfort or saves energy. An accurate prediction is not necessarily a useful automation.

## 7. What I would do next, concretely

I would **not start by implementing a generic model framework**.

Instead, I would run one serious investigation:

> **How predictable is your ventilation behavior, and which factors explain it?**

Explore:

- Time of day and day of week.
- Time relative to waking up.
- Outside temperature and humidity.
- Season and daylight.
- Previous ventilation.
- Showering and cooking.
- Room combinations.
- Ventilation duration and effectiveness.

Then see what naturally emerges as reusable analytical code, what can be learned statistically, and whether any of it is useful for operational automation.

We might discover that a simple conditional distribution is sufficient. Or that your behavior is much less predictable than expected. Both are valuable findings.

---

My guiding principle would be:

**Don't build infrastructure for intelligence in anticipation of needing it. Let successful investigations gradually leave infrastructure behind.**

Each investigation should have the potential to make the next one cheaper, easier and more powerful. Over time, that gives you a learning home without requiring you to first build a machine-learning platform.

USER: I don't want to focus on prediction as a first step. Let's try to optimize behavior based on current observiation, with prediction being a future optimization.
We need a good way how analysis travels into home state and automation

ASSISTANT: I agree. Prediction is an additional capability, not a prerequisite for intelligent behavior.

There is already enormous potential in **understanding the present more accurately, using knowledge gained from the past.**

I would therefore change the focus from a *learning pipeline* to a **continuous refinement of the home-state hierarchy**.

## 1. Three ways analysis can improve rusty-home

I see three fundamentally different outcomes of an investigation.

| Outcome | Example | Integration |
|---|---|---|
| **New understanding** | Dew point alone doesn't adequately describe bedroom moisture risk. | New or improved Rust calculation |
| **Calibrated knowledge** | The bedroom corner cools differently depending on outside temperature. | Empirically determined parameters |
| **Learned relationships** | Thermal comfort depends on several interacting measurements. | Statistical model evaluated in Rust |

None of these require predicting the future.

And not every investigation needs to produce a machine-learning model. Sometimes the best result is a better physical equation or even the removal of an unnecessary condition.

## 2. Make home state the primary integration point

I would establish a strong architectural principle:

> **Analysis improves our understanding of the home. Home state expresses that understanding. Automation acts on it.**

Take your existing `app/src/automation/action/dehumidify.rs`.

The bedroom rule currently considers:

- Mould risk
- Sleep mode
- Fan runtime
- Time since ventilation
- Indoor/outdoor dew-point difference
- Absolute dew-point thresholds

Some of these are operational constraints. Others are attempts to understand the physical situation.

I would aim for a hierarchy more like this:

```text
Temperature ─────────┐
Humidity ────────────┼──► DewPoint
                     │
Outside temperature ─┼──► SurfaceTemperatureEstimate
                     │
                     └──► CondensationRisk
                               │
Humidity history ──────────────┼──► MoistureCondition
                               │
Recent ventilation ────────────┘
                                       │
                                       ▼
                              DehumidificationNeed
```

The automation might eventually look something like:

```rust
let need = ctx.current(DehumidificationNeed::Bedroom)?;

if need.requires_action() {
    // Request appropriate fan speed
}
```

Operational constraints such as sleep mode, minimum runtime and manual overrides would remain separate.

The intelligence moves down the hierarchy, where it becomes reusable, observable and independently testable.

## 3. Introduce calibrated calculations

This is where I would connect offline analysis to Rust.

Consider a calculation that estimates how cold a bedroom surface is. Instead of embedding empirically chosen constants throughout Rust code, we could distinguish between the calculation and its calibration.

```rust
pub struct SurfaceTemperatureCalibration {
    pub temperature_factor: f64,
    pub thermal_inertia: Duration,
    pub measurement_offset: DegreeCelsius,
}
```

```rust
pub fn estimate_surface_temperature(
    indoor: DegreeCelsius,
    outdoor: DegreeCelsius,
    calibration: &SurfaceTemperatureCalibration,
) -> DegreeCelsius {
    // Physical or empirically fitted calculation
}
```

Analysis determines which parameters best describe **your apartment**.

Rust implements the calculation.

The same principle applies to occupancy, comfort, moisture, solar gain, ventilation effectiveness and many other states.

Initially, I would even keep the calibrated parameters in Rust. External artifacts become useful once recalibration happens frequently enough to justify them.

## 4. Every sophisticated home state gets an analytical counterpart

This is perhaps the most important structural change I would suggest.

```text
app/src/home_state/items/
├── thermal_comfort.rs
├── moisture_condition.rs
└── ventilation_effectiveness.rs

analysis/
├── thermal_comfort/
│   ├── investigate.py
│   ├── calibrate.py
│   └── findings.md
├── moisture_condition/
│   ├── investigate.py
│   └── findings.md
└── ventilation_effectiveness/
    ├── investigate.sql
    └── findings.md
```

Not necessarily a strict one-to-one mapping. Simple calculations don't need analytical counterparts.

But for the sophisticated ones, we retain:

- Why the calculation exists.
- Which observations support it.
- How its parameters were determined.
- How well it performs.
- How to recalibrate it.
- Which limitations are known.

Today, some of this knowledge already lives in your documentation. I would complement it with **executable, reproducible analysis**.

## 5. Establish a feedback loop

Your new home-state persistence makes this particularly attractive.

```text
       Historical measurements
                  │
                  ▼
              Analysis
                  │
                  ▼
       Improved understanding
                  │
                  ▼
       Home-state calculation
                  │
                  ▼
              Automation
                  │
                  ▼
         Observable outcomes
                  │
                  └──────────────► Analysis
```

For example, after introducing a new `MoistureCondition` calculation, we could initially publish it as a home state **without using it in automation**.

After collecting sufficient observations, we could investigate:

- Does it identify actual problematic conditions?
- Does it react unnecessarily to short disturbances?
- How does it compare to the existing calculation?
- In which situations would automation behave differently?
- Are those differences desirable?

Only then connect it to automation.

This gives us a natural **shadow mode** for new intelligence, largely using infrastructure you already have.

## 6. The kinds of home states I would explore

I would particularly focus on introducing continuous, meaningful quantities instead of premature binary decisions.

| Home state | What it expresses |
|---|---|
| `ThermalComfort` | How warm or cold an occupied position feels |
| `MoistureSeverity` | How problematic the current moisture situation is |
| `VentilationEffectiveness` | How effectively current ventilation removes moisture or heat |
| `HeatingEffectiveness` | How much heating effect is currently observed |
| `OccupancyConfidence` | Strength of evidence that a room is occupied |
| `SolarHeatGain` | Estimated current contribution from sunlight |
| `ThermalStorage` | Estimated heat retained in room surfaces and contents |
| `DehumidificationNeed` | How strongly the current conditions justify intervention |

These don't all need to be probabilities. They could be physical quantities, normalized scores, distributions or categorical assessments.

The important thing is that they describe the situation, rather than prescribing a device command.

---

## My recommendation

I would establish a standard workflow for developing sophisticated home states:

1. **Investigate** historical observations.
2. **Formulate** a physical or statistical explanation.
3. **Calibrate** it against your apartment.
4. **Implement** it as a derived home state.
5. **Observe** it without influencing automation.
6. **Validate** it against actual outcomes.
7. **Integrate** it into automation.
8. **Revisit** it when sufficient new evidence exists.

This workflow could eventually become an agent skill, allowing you to delegate much of it simply by describing an improvement you want.

And I would make one further distinction that I think will matter considerably:

**The analysis shouldn't merely help us find better thresholds. It should help us discover better quantities to base decisions on.**

That's where I expect the biggest improvement in the intelligence of rusty-home, even without any prediction whatsoever.

USER: Sounds like a good starting point to try out. We need a clear path for AI, a workflow that knows what you just explained to me.
One piece is missing: user feedback. I should be able to persist something like "today at 8:30, the heating turned on, but I was already feeling comfortable"
Maybe a user feedback log, not bound to a specific item. Just collecting real-life observation, and ideally establishing an easy way (like API) to feed it in. This is the one most valuable feedback the learning loop can get

ASSISTANT: Absolutely. I would actually prioritize this **before any new analytical capabilities**. Every day without feedback collection is a day of valuable information we cannot reconstruct later.

We can reconstruct the temperature in your living room last winter. We cannot reconstruct how comfortable you felt.

I see this as two complementary additions to rusty-home.

# 1. A human observation log

I would introduce a new context called `feedback`, independent of home state, automation and triggers.

```text
app/src/feedback/
├── mod.rs
├── service.rs
├── domain/
│   └── mod.rs
└── adapter/
    ├── db/
    └── http_server.rs
```

The domain model should deliberately remain simple.

```rust
pub struct Feedback {
    pub id: FeedbackId,
    pub recorded_at: DateTime,
    pub observed_at: DateTime,
    pub text: String,
}
```

The distinction between recording time and observation time is important. You might report something in the evening that happened in the morning.

### No mandatory categorization

I would want you to be able to record anything:

> The heating turned on at 8:30, but I was already feeling comfortable.

> The bedroom feels surprisingly cold despite the temperature.

> I opened the windows because of cooking smells, not humidity.

> The apartment feels wonderful today.

> The dehumidifier is annoying while watching TV.

> I'm on vacation this week. My daily routine is completely different.

> I really liked how the heating behaved this morning.

Positive feedback is just as valuable as negative feedback. And observations that explain your behavior can prevent us from drawing incorrect conclusions from sensor data.

I would **not require a room, device, category, rating or home-state identifier**. Anything that introduces friction will reduce how frequently you use it.

### HTTP API

You already have HTTP infrastructure and an energy-meter frontend we can follow.

```http
POST /feedback
Content-Type: application/json

{
  "text": "The heating turned on, but I was already comfortable.",
  "observed_at": "2026-12-21T08:30:00+01:00"
}
```

`observed_at` defaults to the current time.

An Apple Shortcut could provide:

- Dictation from your iPhone or Apple Watch.
- Text input.
- An optional observation time.
- Submission to the API.

Ideally, recording feedback takes less than ten seconds.

I wouldn't put AI into this ingestion path. Store the original observation exactly as provided. If the text contains a different or approximate time, an AI can resolve that during analysis, retaining any uncertainty.

# 2. Feedback becomes a first-class analytical dataset

Extend your existing Parquet export:

```text
parquet/
├── device_state/
├── home_state/
├── series_catalog.parquet
├── user_trigger.parquet
├── energy_reading.parquet
└── feedback.parquet          ← New
```

This means an AI investigating heating can immediately access both **objective measurements and subjective experiences**.

For example, it could reconstruct the following hypothetical situation:

| Observation | Value |
|---|---|
| Feedback | Already comfortable when heating started |
| Room temperature | 20.4 °C |
| Radiator temperature | 32.1 °C |
| Outside temperature | 4.2 °C |
| Solar gain | High |
| Heating target | 21 °C |
| Calculated comfort | Slightly cold |
| Experienced comfort | Comfortable |

The discrepancy between calculated and experienced comfort becomes particularly interesting.

Over months, we accumulate something that is otherwise extremely difficult to obtain: **real-world labels for subjective home states**.

However, no feedback must not be interpreted as satisfaction. You are much more likely to report unusual or annoying behavior than ordinary comfort.

# 3. A dedicated AI workflow

I would introduce a new skill alongside your existing `analyze-home-data` skill.

```text
.agents/skills/
├── analyze-home-data/
│   └── SKILL.md
└── improve-home-behavior/
    └── SKILL.md
```

They have different responsibilities:

| Skill | Responsibility |
|---|---|
| `analyze-home-data` | How to access, interpret and analyze historical data |
| `improve-home-behavior` | How to turn observations and findings into better home behavior |

The second skill would use the first one.

Its workflow would look approximately like this:

### Phase 1 — Understand

- Read relevant domain documentation and existing implementation.
- Search historical user feedback, including apparently unrelated observations.
- Identify previous investigations and known limitations.
- Clarify what good behavior means.

### Phase 2 — Investigate

- Reconstruct relevant situations.
- Compare positive and negative examples.
- Investigate correlations and physical explanations.
- Identify missing information and competing hypotheses.

### Phase 3 — Design

- Prefer improving existing home states over introducing new ones.
- Prefer meaningful physical quantities over arbitrary scores.
- Separate current conditions from operational decisions.
- Identify reusable calculations and calibration requirements.
- Avoid prediction unless explicitly requested or justified.

### Phase 4 — Implement

- Preserve reproducible analytical work.
- Implement or improve the derived home state.
- Add representative test scenarios.
- Document assumptions, evidence and limitations.
- Initially leave automation unchanged where validation is necessary.

### Phase 5 — Validate

- Compare calculated states with human feedback.
- Examine disagreements and unexpected behavior.
- Evaluate historical and newly collected observations.
- Determine whether the improvement is sufficiently reliable.

### Phase 6 — Integrate

- Simplify automation using the improved home state.
- Preserve explicit intentions and operational constraints.
- Evaluate actual outcomes after deployment.

Not every investigation needs to complete every phase.

# 4. Eventually, let AI actively seek feedback

Once this foundation exists, we could go considerably further.

Imagine you receive a notification:

> I'm currently evaluating an improved thermal comfort calculation. How does the living room feel right now?
>
> **Cold · Slightly cold · Comfortable · Slightly warm · Warm**

The home asks specifically when your answer would provide useful information.

For example:

- Two competing comfort calculations disagree.
- Current conditions are poorly represented in existing feedback.
- A recently changed automation needs validation.
- A particularly unusual situation occurs.

These are opportunities to collect information that passive observation cannot provide.

I would introduce an interruption budget, perhaps two or three questions per week, and only during active investigations. You shouldn't become a permanent test subject in your own apartment.

# 5. The resulting architecture

```text
       Sensors                     Human observations
          │                                │
     DeviceState                       Feedback
          │                                │
      HomeState                            │
          │                                │
      Automation                           │
          │                                │
          └──────────── SQLite ─────────────┘
                          │
                       Parquet
                          │
                     AI Analysis
                          │
                Improved understanding
                          │
                 HomeState refinement
                          │
                  Better automation
```

There is no permanent AI dependency in the operational system.

## Where I would start

In this order:

1. **Feedback context**, SQLite persistence and HTTP endpoint.
2. **Apple Shortcut** for convenient everyday collection.
3. **Parquet export** and integration into `analyze-home-data`.
4. **`improve-home-behavior` skill** establishing the development workflow.
5. First real investigation using that workflow, refining it based on experience.

I would deliberately postpone model artifacts, scheduled AI jobs, automatic categorization and generic analytical frameworks.

The crucial change is that we are no longer optimizing the apartment exclusively against measurements.

**We are optimizing it against your experience of living there.**
