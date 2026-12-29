use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::task::{Poll, Waker};
use std::time::Instant;

use boa_engine::builtins::promise::PromiseState;
use boa_engine::context::{ContextBuilder, HostHooks};
use boa_engine::job::{Job, JobExecutor};
use boa_engine::object::builtins::JsPromise;
use boa_engine::object::{FunctionObjectBuilder, JsObject};
use boa_engine::property::PropertyKey;
use boa_engine::realm::Realm;
use boa_engine::{
    Context, Finalize, JsError, JsNativeError, JsResult, JsString, JsValue, NativeFunction, Script,
    Source, Trace,
};
use syrup_core::json::Value;

use crate::convert::{check_nesting, to_json};
use crate::engine::{Command, Native, ScriptError, Settings};

/// How much work happens between two looks at the clock.
const BUDGET: u32 = 10_000;

#[derive(Clone, Trace, Finalize)]
struct Shared(#[unsafe_ignore_trace] Rc<RefCell<Native>>);

/// Keeps the work of promises until the script is done.
#[derive(Default)]
struct Jobs(RefCell<VecDeque<Job>>);

impl JobExecutor for Jobs {
    fn enqueue_job(self: Rc<Self>, job: Job, _context: &mut Context) {
        self.0.borrow_mut().push_back(job);
    }

    fn run_jobs(self: Rc<Self>, _context: &mut Context) -> JsResult<()> {
        Ok(())
    }
}

/// Checks the text for `eval` and `new Function`.
struct Hooks;

impl HostHooks for Hooks {
    fn ensure_can_compile_strings(
        &self,
        _realm: Realm,
        parameters: &[JsString],
        body: &JsString,
        _direct: bool,
        _context: &mut Context,
    ) -> JsResult<()> {
        parameters
            .iter()
            .chain([body])
            .try_for_each(|text| check_nesting(text.to_std_string_lossy().chars()))
    }
}

enum Given {
    Function(Shared),
    Value(Value),
}

struct Interpreter {
    settings: Settings,
    /// What a new context gets again.
    given: Vec<(String, Given)>,
    context: Context,
    jobs: Rc<Jobs>,
}

fn native_error(text: String) -> JsError {
    JsNativeError::error().with_message(text).into()
}

fn call_native(
    _this: &JsValue,
    values: &[JsValue],
    function: &Shared,
    context: &mut Context,
) -> JsResult<JsValue> {
    let values: Vec<Value> = values
        .iter()
        .map(|value| to_json(value, context))
        .collect::<JsResult<_>>()?;
    let mut function = function
        .0
        .try_borrow_mut()
        .map_err(|_| native_error("the function is running already".to_owned()))?;
    let result = catch_unwind(AssertUnwindSafe(|| function(&values)))
        .unwrap_or_else(|_| Err("the function failed".to_owned()));
    JsValue::from_json(&result.map_err(native_error)?, context)
}

fn new_context(settings: Settings) -> JsResult<(Context, Rc<Jobs>)> {
    let jobs = Rc::new(Jobs::default());
    let mut context = ContextBuilder::new()
        .host_hooks(Rc::new(Hooks))
        .job_executor(jobs.clone())
        .build()?;
    let limits = context.runtime_limits_mut();
    limits.set_loop_iteration_limit(settings.loops);
    Ok((context, jobs))
}

impl Interpreter {
    fn new(settings: Settings) -> JsResult<Self> {
        let (context, jobs) = new_context(settings)?;
        Ok(Self {
            settings,
            given: Vec::new(),
            context,
            jobs,
        })
    }

    /// Starts again after a script that did not end by itself.
    fn restart(&mut self) -> JsResult<()> {
        (self.context, self.jobs) = new_context(self.settings)?;
        let given = std::mem::take(&mut self.given);
        for (name, given) in &given {
            self.place(name, given)?;
        }
        self.given = given;
        Ok(())
    }

    fn give(&mut self, name: String, given: Given) -> JsResult<()> {
        let result = self.place(&name, &given);
        self.given.retain(|(old, _)| *old != name);
        self.given.push((name, given));
        result
    }

    /// Puts something under a name such as `synth.gain`, and makes the objects before it.
    fn place(&mut self, name: &str, given: &Given) -> JsResult<()> {
        let context = &mut self.context;
        let mut words: Vec<&str> = name.split('.').collect();
        let last = words.pop().unwrap_or_default();
        let key = |word: &str| PropertyKey::from(JsString::from(word));
        let mut owner = context.global_object();
        for word in words {
            let inner = owner.get(key(word), context)?;
            owner = match inner.as_object() {
                Some(object) => object.clone(),
                None => {
                    let object = JsObject::with_object_proto(context.intrinsics());
                    owner.set(key(word), object.clone(), true, context)?;
                    object
                }
            };
        }
        let value = match given {
            Given::Value(value) => JsValue::from_json(value, context)?,
            Given::Function(function) => {
                let native =
                    NativeFunction::from_copy_closure_with_captures(call_native, function.clone());
                FunctionObjectBuilder::new(context.realm(), native)
                    .name(JsString::from(last))
                    .build()
                    .into()
            }
        };
        owner.set(key(last), value, true, context)?;
        Ok(())
    }

    /// `None` means that the time is over. The context is then in the middle of something.
    fn evaluate(&mut self, script: &str, deadline: Instant) -> Option<JsResult<JsValue>> {
        if let Err(error) = check_nesting(script.chars()) {
            return Some(Err(error));
        }
        let context = &mut self.context;
        let script = match Script::parse(Source::from_bytes(script), None, context) {
            Ok(script) => script,
            Err(error) => return Some(Err(error)),
        };
        let mut result = {
            let mut run = pin!(script.evaluate_async_with_budget(context, BUDGET));
            let mut task = std::task::Context::from_waker(Waker::noop());
            loop {
                match run.as_mut().poll(&mut task) {
                    Poll::Ready(result) => break result,
                    Poll::Pending if Instant::now() >= deadline => return None,
                    Poll::Pending => {}
                }
            }
        };
        loop {
            let job = self.jobs.0.borrow_mut().pop_front();
            let Some(job) = job else {
                break;
            };
            if Instant::now() >= deadline {
                return None;
            }
            let done = match job {
                Job::PromiseJob(job) => job.call(context).map(drop),
                Job::GenericJob(job) => job.call(context).map(drop),
                _ => Err(native_error(
                    "this kind of waiting does not work here".to_owned(),
                )),
            };
            if let Err(error) = done {
                result = Err(error);
            }
        }
        let promise = result
            .as_ref()
            .ok()
            .and_then(|value| value.as_object())
            .and_then(|object| JsPromise::from_object(object.clone()).ok());
        if let Some(promise) = promise {
            result = match promise.state() {
                PromiseState::Pending => Ok(JsValue::undefined()),
                PromiseState::Fulfilled(value) => Ok(value),
                PromiseState::Rejected(error) => Err(JsError::from_opaque(error)),
            };
        }
        Some(result)
    }

    fn run(&mut self, script: &str) -> Result<Value, ScriptError> {
        let deadline = Instant::now() + self.settings.time;
        let result = catch_unwind(AssertUnwindSafe(|| {
            let result = self.evaluate(script, deadline)?;
            let result = result.and_then(|value| to_json(&value, &mut self.context));
            Some(result)
        }));
        let failure = match result {
            Ok(Some(Ok(value))) => return Ok(value),
            Ok(Some(Err(error))) if error.as_engine().is_none() => {
                return Err(ScriptError::Script(error.to_string()));
            }
            Ok(Some(Err(error))) => ScriptError::Script(error.to_string()),
            Ok(None) => ScriptError::TimedOut,
            Err(_) => ScriptError::Script("the script engine failed".to_owned()),
        };
        self.restart().map_err(|_| ScriptError::Stopped)?;
        Err(failure)
    }
}

pub(crate) fn serve(settings: Settings, commands: &Receiver<Command>) {
    let mut interpreter = match Interpreter::new(settings) {
        Ok(interpreter) => interpreter,
        Err(error) => {
            syrup_core::tracing::error!("the script engine cannot start: {error}");
            return;
        }
    };
    while let Ok(command) = commands.recv() {
        let given = match command {
            Command::Run(script, result) => {
                result.send(interpreter.run(&script)).ok();
                continue;
            }
            Command::Register(name, function) => (
                name,
                Given::Function(Shared(Rc::new(RefCell::new(function)))),
            ),
            Command::Set(name, value) => (name, Given::Value(value)),
        };
        if let Err(error) = interpreter.give(given.0, given.1) {
            syrup_core::tracing::warn!("a script changed something that cannot be set: {error}");
        }
    }
}
