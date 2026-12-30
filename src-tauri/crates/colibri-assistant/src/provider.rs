//! The only file that knows how to talk to each provider.

use std::time::Duration;

use colibri_audio::settings::{Provider, Settings};
use genai::adapter::AdapterKind;
use genai::chat::{ChatOptions, ChatRequest, ChatResponse, ReasoningEffort};
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::{Client, ModelIden, ServiceTarget};
use serde::Deserialize;
use serde_json::json;

use crate::Error;

/// Writing a whole song can take minutes.
const PATIENCE: Duration = Duration::from_secs(400);
const SHORT_PATIENCE: Duration = Duration::from_secs(30);
/// What a provider says when something fails can be a whole page.
const MAX_DETAIL: usize = 300;
/// Models that are in the lists of the providers but do not converse.
const OTHER_USES: [&str; 14] = [
    "asr",
    "tts",
    "audio",
    "babbage",
    "davinci",
    "embedding",
    "image",
    "imagen",
    "live",
    "moderation",
    "realtime",
    "transcribe",
    "veo",
    "whisper",
];

/// The first one is the usual one.
pub fn known_models(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Xiaomi => &["mimo-v2.6-flash", "mimo-v2.6-pro"],
        Provider::Anthropic => &["claude-sonnet-5-6", "claude-opus-5-6", "claude-haiku-5-5"],
        Provider::OpenAi => &["gpt-6.2-sol"],
        Provider::Gemini => &["gemini-3.8-flash"],
    }
}

pub fn chosen_model(settings: &Settings) -> String {
    let provider = settings.assistant_provider;
    let chosen = settings.assistant_models.get(&provider);
    chosen.map_or_else(|| known_models(provider)[0].into(), Clone::clone)
}

/// How each one is reached. The addresses are here, and not the ones of genai,
/// so a key can only go to its owner: version 0.7.7 sends the one of Xiaomi to a
/// domain that is not of Xiaomi.
fn service(provider: Provider) -> (AdapterKind, &'static str) {
    match provider {
        // It speaks like OpenAI.
        Provider::Xiaomi => (AdapterKind::OpenAI, "https://api.xiaomimimo.com/v1/"),
        Provider::Anthropic => (AdapterKind::Anthropic, "https://api.anthropic.com/v1/"),
        Provider::OpenAi => (AdapterKind::OpenAI, "https://api.openai.com/v1/"),
        Provider::Gemini => (
            AdapterKind::Gemini,
            "https://generativelanguage.googleapis.com/v1beta/",
        ),
    }
}

/// How much the model thinks before writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Care {
    Quick,
    /// As much as the model wants, which takes several minutes.
    Slow,
}

pub struct Connection {
    provider: Provider,
    key: String,
    client: Client,
}

impl Connection {
    pub fn new(provider: Provider, key: String) -> Result<Self, Error> {
        let (kind, address) = service(provider);
        let secret = key.clone();
        let resolver = ServiceTargetResolver::from_resolver_fn(
            move |target: ServiceTarget| -> Result<ServiceTarget, genai::resolver::Error> {
                Ok(ServiceTarget {
                    endpoint: Endpoint::from_static(address),
                    auth: AuthData::from_single(secret.clone()),
                    model: ModelIden::new(kind, target.model.model_name),
                })
            },
        );
        let client = Client::builder()
            .with_service_target_resolver(resolver)
            .build()
            .map_err(|error| understood(&error))?;
        Ok(Self {
            provider,
            key,
            client,
        })
    }

    /// The models that this key can use. It costs nothing, so it also serves to
    /// try the key.
    pub async fn models(&self) -> Result<Vec<String>, Error> {
        let (kind, address) = service(self.provider);
        let place = (
            Endpoint::from_static(address),
            AuthData::from_single(self.key.clone()),
        );
        let names = self.client.all_model_names(kind, place);
        let names = patient(SHORT_PATIENCE, names).await?;
        let mut models: Vec<_> = names.into_iter().filter(|name| converses(name)).collect();
        // The recommended ones go first.
        let known = known_models(self.provider);
        models.sort_by_key(|name| known.iter().position(|known| known == name).unwrap_or(99));
        Ok(models)
    }

    pub async fn ask(
        &self,
        model: &str,
        chat: ChatRequest,
        care: Care,
    ) -> Result<ChatResponse, Error> {
        let options = ChatOptions::default()
            .with_max_tokens(48_000)
            // Some providers want it back when the conversation goes on.
            .with_capture_reasoning_content(true);
        let options = match (care, self.provider) {
            (Care::Slow, _) => options,
            (Care::Quick, Provider::Xiaomi) => {
                options.with_extra_body(json!({"thinking": {"type": "disabled"}}))
            }
            (Care::Quick, _) => options.with_reasoning_effort(ReasoningEffort::Low),
        };
        patient(PATIENCE, self.client.exec_chat(model, chat, Some(&options))).await
    }
}

fn converses(model: &str) -> bool {
    !model
        .split(['-', '.', '/'])
        .any(|part| OTHER_USES.contains(&part))
}

async fn patient<T>(
    limit: Duration,
    answer: impl Future<Output = genai::Result<T>>,
) -> Result<T, Error> {
    let answer = tokio::time::timeout(limit, answer).await;
    answer
        .map_err(|_| Error::TooSlow)?
        .map_err(|error| understood(&error))
}

fn understood(error: &genai::Error) -> Error {
    let detail = match error {
        // Its text also has everything that was sent.
        genai::Error::ChatResponseGeneration { cause, .. } => cause.clone(),
        genai::Error::WebModelCall { webc_error, .. }
        | genai::Error::WebAdapterCall { webc_error, .. } => {
            if let genai::webc::Error::Reqwest(error) = webc_error
                && (error.is_connect() || error.is_timeout())
            {
                return Error::NoConnection;
            }
            webc_error.to_string()
        }
        other => other.to_string(),
    };
    let detail: String = detail.chars().take(MAX_DETAIL).collect();
    match error.status().map(|status| status.as_u16()) {
        Some(401 | 403) => Error::KeyRefused,
        Some(402) => Error::NoCredit,
        Some(404) => Error::UnknownModel,
        // Each one says in its own way that there is no money.
        Some(400 | 429)
            if ["credit", "quota", "balance"]
                .iter()
                .any(|word| detail.contains(word)) =>
        {
            Error::NoCredit
        }
        // Gemini says it with a 400.
        Some(400) if detail.contains("API_KEY_INVALID") || detail.contains("API key not valid") => {
            Error::KeyRefused
        }
        Some(429) => Error::TooManyRequests,
        _ => Error::ProviderFailed { detail },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_models_that_converse_are_offered() {
        assert!(converses("mimo-v2.6-flash"));
        assert!(converses("claude-opus-5-6"));
        assert!(!converses("mimo-v2.5-tts-voiceclone"));
        assert!(!converses("text-embedding-3-large"));
    }

    #[test]
    fn each_provider_has_its_model() {
        let mut settings = Settings::default();
        assert_eq!(chosen_model(&settings), "mimo-v2.6-flash");
        settings
            .assistant_models
            .insert(Provider::Xiaomi, "mimo-v2.6-pro".into());
        assert_eq!(chosen_model(&settings), "mimo-v2.6-pro");
        settings.assistant_provider = Provider::Gemini;
        assert_eq!(chosen_model(&settings), "gemini-3.8-flash");
    }
}
