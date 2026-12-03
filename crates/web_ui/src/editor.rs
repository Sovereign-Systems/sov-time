// sovereign-rust/v1 {"id":"web_ui.editor","purpose":"Manage bounded task drafts, exact input validation, and scenario settings for the workbench."}

use sov_time_browser_interop::{ScenarioFile, TaskTextError};
use sov_time_contracts::{Policy, ScenarioOptions, TaskInput};

pub(crate) const TASK_LIMIT: usize = 32;
pub(crate) const FIELDS: [&str; 4] = ["Task ID", "Execution C", "Period T", "Deadline D"];
pub(crate) const COLORS: [(&str, &str); 8] = [
    ("Cyan", "#38bdf8"),
    ("Emerald", "#34d399"),
    ("Amber", "#fbbf24"),
    ("Lavender", "#a78bfa"),
    ("Rose", "#fb7185"),
    ("Sky", "#818cf8"),
    ("Mint", "#a3e635"),
    ("Orange", "#fb923c"),
];

#[derive(Clone)]
pub(crate) struct Row {
    pub fields: [String; 4],
    pub color: usize,
}

impl Row {
    fn from_task(task: TaskInput, index: usize) -> Self {
        Self {
            fields: [
                task.id.to_string(),
                task.execution.to_string(),
                task.period.to_string(),
                task.deadline.to_string(),
            ],
            color: index.checked_rem(COLORS.len()).unwrap_or_default(),
        }
    }

    pub fn task(&self) -> Option<TaskInput> {
        let [id, execution, period, deadline] = &self.fields;
        Some(TaskInput {
            id: id.parse().ok()?,
            execution: execution.parse().ok()?,
            period: period.parse().ok()?,
            deadline: deadline.parse().ok()?,
        })
    }
}

pub(crate) struct Draft {
    pub rows: Vec<Row>,
    pub policy: Policy,
    pub bounds: [String; 4],
}

impl Draft {
    pub fn from_file(file: ScenarioFile) -> Self {
        let options = file.options;
        Self {
            rows: to_rows(file.tasks),
            policy: options.policy,
            bounds: [
                options.horizon.to_string(),
                options.analysis_budget.to_string(),
                options.step_budget.to_string(),
                options.timeline_capacity.to_string(),
            ],
        }
    }

    pub fn preset(id: &str) -> Self {
        crate::examples::load(id)
            .or_else(|| crate::examples::load("basic"))
            .map_or_else(
                || Self {
                    rows: Vec::new(),
                    policy: Policy::EarliestDeadlineFirst,
                    bounds: ["20".into(), "4096".into(), "4096".into(), "1024".into()],
                },
                Self::from_file,
            )
    }

    pub fn tasks_and_options(&self) -> Result<(Vec<TaskInput>, ScenarioOptions), String> {
        let mut tasks = Vec::with_capacity(self.rows.len());
        for (index, row) in self.rows.iter().enumerate() {
            let error = self.errors(index, row).into_iter().flatten().next();
            if let Some(error) = error {
                return Err(format!(
                    "Task row {}: {error}",
                    index.checked_add(1).unwrap_or_default()
                ));
            }
            let task = row
                .task()
                .ok_or_else(|| "A task field could not be parsed.".to_string())?;
            tasks.push(task);
        }
        let [horizon, proof, steps, slots] = &self.bounds;
        let options = ScenarioOptions {
            policy: self.policy,
            horizon: horizon
                .parse()
                .map_err(|_| "Enter an unsigned integer horizon.")?,
            analysis_budget: proof
                .parse()
                .map_err(|_| "Enter a valid analysis budget.")?,
            step_budget: steps.parse().map_err(|_| "Enter a valid step budget.")?,
            timeline_capacity: slots
                .parse()
                .map_err(|_| "Enter a valid timeline capacity.")?,
        };
        Ok((tasks, options))
    }

    pub fn errors(&self, index: usize, row: &Row) -> [Option<&'static str>; 4] {
        let [id, execution, period, deadline] = &row.fields;
        let id = id.parse::<u32>();
        let execution = execution.parse::<u64>();
        let period = period.parse::<u64>();
        let deadline = deadline.parse::<u64>();
        let mut id_error = id.is_err().then_some("Enter an unsigned 32-bit ID.");
        if let Ok(id) = id
            && self.rows.iter().enumerate().any(|(other, row)| {
                other != index
                    && row
                        .fields
                        .first()
                        .and_then(|field| field.parse::<u32>().ok())
                        == Some(id)
            })
        {
            id_error = Some("Task ID must be unique.");
        }
        [
            id_error,
            match (&execution, &deadline) {
                (Ok(0), _) => Some("C must be positive."),
                (Ok(c), Ok(d)) if c > d => Some("C must be ≤ D."),
                (Ok(_), _) => None,
                (Err(_), _) => Some("Enter unsigned integer ticks for C."),
            },
            match &period {
                Ok(0) => Some("T must be positive."),
                Ok(_) => None,
                Err(_) => Some("Enter unsigned integer ticks for T."),
            },
            match (&deadline, &period) {
                (Ok(0), _) => Some("D must be positive."),
                (Ok(d), Ok(t)) if d > t => Some("D must be ≤ T."),
                (Ok(_), _) => None,
                (Err(_), _) => Some("Enter unsigned integer ticks for D."),
            },
        ]
    }

    pub fn add(&mut self, duplicate: Option<usize>) {
        if self.rows.len() >= TASK_LIMIT {
            return;
        }
        let Some(id) = (1..=33_u32).find(|candidate| {
            self.rows.iter().all(|row| {
                row.fields
                    .first()
                    .and_then(|field| field.parse::<u32>().ok())
                    .as_ref()
                    != Some(candidate)
            })
        }) else {
            return;
        };
        let mut row = duplicate
            .and_then(|index| self.rows.get(index))
            .cloned()
            .unwrap_or_else(|| {
                Row::from_task(
                    TaskInput {
                        id,
                        execution: 1,
                        period: 4,
                        deadline: 4,
                    },
                    self.rows.len(),
                )
            });
        if let Some(field) = row.fields.first_mut() {
            *field = id.to_string();
        }
        self.rows.push(row);
    }
}

pub(crate) fn to_rows(tasks: Vec<TaskInput>) -> Vec<Row> {
    tasks
        .into_iter()
        .enumerate()
        .map(|(index, task)| Row::from_task(task, index))
        .collect()
}

pub(crate) fn policy_code(policy: Policy) -> &'static str {
    match policy {
        Policy::EarliestDeadlineFirst => "edf",
        Policy::RateMonotonic => "rm",
        Policy::DeadlineMonotonic => "dm",
    }
}

pub(crate) fn policy_name(policy: Policy) -> &'static str {
    match policy {
        Policy::EarliestDeadlineFirst => "EDF",
        Policy::RateMonotonic => "RM",
        Policy::DeadlineMonotonic => "DM",
    }
}

pub(crate) fn select_policy(value: &str) -> Option<Policy> {
    match value {
        "edf" => Some(Policy::EarliestDeadlineFirst),
        "rm" => Some(Policy::RateMonotonic),
        "dm" => Some(Policy::DeadlineMonotonic),
        _ => None,
    }
}

pub(crate) fn text_error(error: TaskTextError) -> String {
    match error {
        TaskTextError::TooLarge => "Task input exceeds 65,536 bytes.".into(),
        TaskTextError::TooManyTasks => "Enter at most 32 tasks.".into(),
        TaskTextError::InvalidRow(row) => {
            format!("Row {row} requires four unsigned integers: ID, execution, period, deadline.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Draft, TASK_LIMIT};

    #[test]
    fn structured_rows_keep_exact_ticks_and_duplicate_ids_are_unique() -> Result<(), &'static str> {
        let mut draft = Draft::preset("basic");
        draft.add(Some(0));
        let (tasks, _) = draft.tasks_and_options().map_err(|_| "valid duplicate")?;
        assert_eq!(tasks.last().map(|task| task.id), Some(3));
        let row = draft.rows.last_mut().ok_or("task row")?;
        let [id, _, period, deadline] = &mut row.fields;
        *period = u64::MAX.to_string();
        *deadline = "9007199254740993".into();
        *id = "1".into();
        assert!(draft.tasks_and_options().is_err());
        let [id, ..] = &mut draft.rows.last_mut().ok_or("task row")?.fields;
        *id = "3".into();
        let (tasks, _) = draft.tasks_and_options().map_err(|_| "valid exact ticks")?;
        assert_eq!(
            tasks.last().map(|task| task.deadline),
            Some(9_007_199_254_740_993)
        );
        for _ in 0..=TASK_LIMIT {
            draft.add(None);
        }
        assert_eq!(draft.rows.len(), TASK_LIMIT);
        Ok(())
    }
}
