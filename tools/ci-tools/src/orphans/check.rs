// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Reading the workflows' jobs and steps.

use super::*;

impl Check<'_> {
    pub(super) fn jobs(&self, name: &str) -> &Map {
        &self
            .flows
            .iter()
            .find(|flow| flow.name == name)
            .expect("a workflow read")
            .jobs
    }

    /// A job's matrix rows: one empty row without a matrix, the computed matrix's
    /// rows, the include rows or the product of the axes.
    pub(super) fn matrix_rows(&self, job: &Node, where_: &str) -> Result<Vec<Row>, Stop> {
        let rows = match at(Some(job), &["strategy", "matrix"]) {
            None => Some(vec![Vec::new()]),
            Some(Node::Str(matrix)) if matrix == CRATE_MATRIX => {
                return Ok(crates::crates(self.root, true)?);
            }
            Some(Node::Str(matrix)) if matrix == PYTHON_MATRIX => Some(
                // The scheduled run's rows, the widest the matrix gets.
                crate::app_ci::mcp_python_matrix("schedule", true)
                    .iter()
                    .map(|(os, python)| {
                        vec![
                            ("os".into(), (*os).into()),
                            ("python".into(), (*python).into()),
                        ]
                    })
                    .collect(),
            ),
            // Every system, as each event except a pull request runs.
            Some(Node::Map(matrix))
                if matches!(matrix.as_slice(), [(key, Node::Str(list))]
                    if key == "os" && [CHECK_OS, PARITY_OS].contains(&list.as_str())) =>
            {
                Some(
                    HOSTED
                        .map(|(os, _)| vec![("os".into(), os.into())])
                        .to_vec(),
                )
            }
            Some(Node::Map(matrix)) if matrix.len() == 1 && matrix[0].0 == "include" => {
                include_rows(&matrix[0].1)
            }
            Some(Node::Map(matrix))
                if !matrix
                    .iter()
                    .any(|(key, _)| key == "include" || key == "exclude") =>
            {
                product_rows(matrix)
            }
            _ => None,
        };
        rows.ok_or_else(|| {
            Stop::Unreadable(format!(
                "{where_}: the matrix is outside the matrix grammar"
            ))
        })
    }

    /// As holds, for a job in a call with these inputs: whether its condition
    /// can hold, and in turn that of each job it needs, as it runs only when they
    /// succeed. No such job may have continue-on-error.
    pub(super) fn runnable(
        &self,
        name: &str,
        job_id: &str,
        inputs: &Inputs,
        free: Option<Needs>,
        depth: usize,
    ) -> Result<Option<Needs>, Stop> {
        let where_ = format!("{WORKFLOWS}/{name} job {job_id}");
        if depth > DEPTH {
            return Err(failed(format!("{where_}: its needs form a loop")));
        }
        let jobs = self.jobs(name);
        let job = lookup(jobs, job_id).expect("context() checked each need is a job");
        if at(Some(job), &["continue-on-error"]).is_some() {
            return Err(Stop::Unreadable(format!(
                "{where_}: continue-on-error is outside the grammar"
            )));
        }
        let names = context(inputs, job, jobs, &where_)?;
        let mut free = free;
        for need in needed(job, &where_)? {
            free = self.runnable(name, &need, inputs, free, depth + 1)?;
        }
        holds(at(Some(job), &["if"]), &where_, name, &names, free, false)
    }

    /// The string inputs of each call of a reusable workflow, once for each row
    /// of the caller's matrix, with the needs outputs the caller requires to run,
    /// or None when it cannot. A caller must not be reusable itself.
    pub(super) fn calls(&self, name: &str) -> Result<Vec<(Inputs, Option<Needs>)>, Stop> {
        let flow = self
            .flows
            .iter()
            .find(|flow| flow.name == name)
            .map(|flow| &flow.node);
        let defaults = input_defaults(flow);
        let uses = Node::Str(format!("./{WORKFLOWS}/{name}"));
        let mut found = Vec::new();
        for Flow {
            name: caller,
            node: flow,
            jobs,
        } in &self.flows
        {
            for (job_id, job) in jobs {
                if at(Some(job), &["uses"]) != Some(&uses) {
                    continue;
                }
                let where_ = format!("{WORKFLOWS}/{caller} job {job_id}");
                if reusable(flow) {
                    return Err(Stop::Unreadable(format!(
                        "{where_}: a reusable workflow's call of another is outside the grammar"
                    )));
                }
                let free = self.runnable(caller, job_id, &Inputs::new(), Some(Needs::new()), 0)?;
                let given = match at(Some(job), &["with"]) {
                    Some(Node::Map(given)) => given.as_slice(),
                    _ => &[],
                };
                for row in self.matrix_rows(job, &where_)? {
                    let mut inputs = defaults.clone();
                    for (key, value) in given {
                        if defaults.contains_key(key) {
                            inputs.insert(
                                key.clone(),
                                substitute(&py_str(value), &Inputs::new(), &row),
                            );
                        }
                    }
                    found.push((inputs, free.clone()));
                }
            }
        }
        Ok(found)
    }

    /// Calls each with (where, working directory, commands, PYTEST_ADDOPTS,
    /// whether it can run) for each step that names a test runner, for each call
    /// and matrix row, whether or not it can run there.
    pub(super) fn test_steps(&self, each: &mut Each) -> Result<(), Stop> {
        for Flow {
            name,
            node: flow,
            jobs,
        } in &self.flows
        {
            for (job_id, job) in jobs {
                let where_ = format!("{WORKFLOWS}/{name} job {job_id}");
                let steps = self.job_steps(flow, job, &where_)?;
                if steps.is_empty() {
                    continue;
                }
                let rows = self.matrix_rows(job, &where_)?;
                let calling = self.calling(flow, name)?;
                for (inputs, free) in calling {
                    let running = self.runnable(name, job_id, &inputs, free, 0)?;
                    let names = context(&inputs, job, jobs, &where_)?;
                    for row in &rows {
                        for step in &steps {
                            let names = step_names(&names, job, &inputs, row, step)?;
                            let reached = holds(
                                at(Some(step.step), &["if"]),
                                &step.here,
                                name,
                                &names,
                                running.clone(),
                                true,
                            )?;
                            let directory = substitute(&step.directory, &inputs, &[]);
                            each(
                                &step.here,
                                &directory,
                                &step.found,
                                &step.addopts,
                                reached.is_some(),
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// A job's steps that name a test runner.
    pub(super) fn job_steps<'a>(
        &self,
        flow: &'a Node,
        job: &'a Node,
        where_: &str,
    ) -> Result<Vec<Step<'a>>, Stop> {
        let mut steps = Vec::new();
        let listed = match at(Some(job), &["steps"]) {
            Some(Node::List(steps)) => steps.as_slice(),
            _ => &[],
        };
        for (index, step) in listed.iter().enumerate() {
            let Some(Node::Str(script)) = at(Some(step), &["run"]) else {
                continue;
            };
            if !TESTS.is_match(&script.replace("\\\n", "")) {
                continue;
            }
            steps.push(self.read_step(
                flow,
                job,
                step,
                format!("{where_} step {}", index + 1),
                script,
            )?);
        }
        Ok(steps)
    }

    /// The inputs and needs outputs of each call of a workflow's jobs.
    pub(super) fn calling(
        &self,
        flow: &Node,
        name: &str,
    ) -> Result<Vec<(Inputs, Option<Needs>)>, Stop> {
        let mut calling = if reusable(flow) {
            self.calls(name)?
        } else {
            vec![(Inputs::new(), Some(Needs::new()))]
        };
        // Without a call, its steps are read without inputs, in a run that cannot happen.
        if calling.is_empty() {
            calling.push((Inputs::new(), None));
        }
        Ok(calling)
    }

    pub(super) fn read_step<'a>(
        &self,
        flow: &'a Node,
        job: &'a Node,
        step: &'a Node,
        here: String,
        script: &str,
    ) -> Result<Step<'a>, Stop> {
        if at(Some(step), &["continue-on-error"]).is_some() {
            return Err(Stop::Unreadable(format!(
                "{here}: continue-on-error is outside the step grammar"
            )));
        }
        let shell = setting(flow, job, step, "shell");
        if shell.is_some_and(|shell| *shell != Node::Str("bash".into())) {
            return Err(Stop::Unreadable(format!(
                "{here}: shell {} is outside the step grammar",
                repr_node(shell.expect("checked"))
            )));
        }
        let env = step_env(flow, job, step, &here)?;
        let directory = setting(flow, job, step, "working-directory")
            .filter(|directory| truthy(Some(directory)))
            .map_or_else(|| ".".into(), py_str);
        let addopts = lookup(&env, "PYTEST_ADDOPTS")
            .map(py_str)
            .unwrap_or_default();
        let several = shell.is_none() && splitlines(strip(script)).len() > 1;
        Ok(Step {
            found: commands(&here, script)?,
            here,
            step,
            directory,
            addopts,
            several,
        })
    }
}
