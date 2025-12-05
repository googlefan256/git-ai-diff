use bytes::{Buf, BytesMut};
use futures_util::{StreamExt, TryStreamExt};
use reqwest::header::HeaderMap;
use sonic_rs::JsonValueTrait;
use tokio_util::{
    codec::{Decoder, FramedRead},
    io::StreamReader,
};

pub struct DoubleNewLineCodec;

impl Decoder for DoubleNewLineCodec {
    type Item = String;
    type Error = anyhow::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        if let Some(i) = src.windows(2).position(|w| w == b"\n\n") {
            let chunk = src.split_to(i);
            src.advance(2);
            let s = String::from_utf8(chunk.to_vec())?;
            return Ok(Some(s));
        }
        Ok(None)
    }
}

static RE_REPLACER: once_cell::sync::Lazy<regex::Regex> =
    once_cell::sync::Lazy::new(|| regex::Regex::new(r"\{%\s*([a-zA-Z0-9_]+)\s*%\}").unwrap());

pub struct GenerateCommitMessage {
    pub diffs: String,
    pub model: String,
    pub api_base: reqwest::Url,
    pub system_prompt: String,
    pub client: reqwest::Client,
    pub xml_formatter: Option<String>,
}

impl GenerateCommitMessage {
    pub async fn json_stream(
        &self,
        path: &str,
        body: sonic_rs::Value,
    ) -> anyhow::Result<impl futures_util::Stream<Item = anyhow::Result<String>>> {
        let response = self
            .client
            .post(self.api_base.join(path)?)
            .body(sonic_rs::to_string(&body)?.as_bytes().to_vec())
            .send()
            .await?;
        let stream = FramedRead::new(
            StreamReader::new(
                response
                    .bytes_stream()
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)),
            ),
            DoubleNewLineCodec,
        );
        Ok(stream)
    }
    pub async fn json(&self, path: &str, body: sonic_rs::Value) -> anyhow::Result<sonic_rs::Value> {
        let response: sonic_rs::Value = sonic_rs::from_str(
            &self
                .client
                .post(self.api_base.join(path)?)
                .body(sonic_rs::to_string(&body)?.as_bytes().to_vec())
                .send()
                .await?
                .text()
                .await?,
        )?;
        Ok(response)
    }
    fn maybe_xml_format_output(&self, output: &str) -> anyhow::Result<String> {
        if let Some(formatter) = &self.xml_formatter {
            let formatted = RE_REPLACER.replace_all(formatter, |caps: &regex::Captures| {
                let key = &caps[1];
                let tag_regex = regex::Regex::new(&format!(r"<{0}>(?s)(.*?)</{0}>", key)).unwrap();
                if let Some(tag_caps) = tag_regex.captures(output) {
                    tag_caps[1].to_string()
                } else {
                    "".to_string()
                }
            });
            Ok(formatted.to_string())
        } else {
            Ok(output.to_string())
        }
    }
    pub fn new(
        diffs: String,
        api_key: String,
        model: String,
        api_base: String,
        system_prompt: String,
        xml_formatter: Option<String>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            diffs,
            model,
            api_base: reqwest::Url::parse(&api_base)?,
            system_prompt,
            client: reqwest::Client::builder()
                .default_headers({
                    let mut headers = HeaderMap::new();
                    headers.insert(
                        "Authorization",
                        format!("Bearer {}", api_key).parse().unwrap(),
                    );
                    headers.insert("Content-Type", "application/json".parse().unwrap());
                    headers
                })
                .build()?,
            xml_formatter,
        })
    }
    pub async fn responses_nostream(&self) -> anyhow::Result<String> {
        let response = self
            .json(
                "responses",
                sonic_rs::json!({
                                "model": self.model,
                                "input": self.diffs,
                                "system_prompt": self.system_prompt,
                }),
            )
            .await?;
        let text = response
            .get("output")
            .and_then(|o| o.get(0))
            .and_then(|o0| o0.get("content"))
            .and_then(|c| c.get(0))
            .and_then(|c0| c0.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("");
        Ok(self.maybe_xml_format_output(text)?)
    }
    pub async fn completions_nostream(&self) -> anyhow::Result<String> {
        let response = self
            .json(
                "chat/completions",
                sonic_rs::json!({
                    "model": self.model,
                    "messages": [
                        {"role": "system", "content": self.system_prompt},
                        {"role": "user", "content": self.diffs},
                    ],
                    "stream": false,
                }),
            )
            .await?;
        let text = response
            .get("choices")
            .and_then(|choices| choices.get(0))
            .and_then(|choice0| choice0.get("message"))
            .and_then(|message| message.get("content"))
            .and_then(|content| content.as_str())
            .unwrap_or("");
        Ok(self.maybe_xml_format_output(text)?)
    }
    pub async fn completions_stream(
        &self,
    ) -> anyhow::Result<impl futures_util::Stream<Item = anyhow::Result<String>>> {
        let stream = self
            .json_stream(
                "chat/completions",
                sonic_rs::json!({
                    "model": self.model,
                    "messages": [
                        {"role": "system", "content": self.system_prompt},
                        {"role": "user", "content": self.diffs},
                    ],
                    "stream": true,
                }),
            )
            .await?;
        Ok(stream.filter_map(async move |item| {
            let chunk = match item {
                Ok(c) => c,
                Err(e) => return Some(Err(e)),
            };
            if chunk.starts_with("data: ") {
                let data = chunk.trim_start_matches("data: ").trim();
                if data == "[DONE]" {
                    return None;
                }
                let json: sonic_rs::Value = match sonic_rs::from_str(data) {
                    Ok(j) => j,
                    Err(e) => return Some(Err(anyhow::anyhow!(e))),
                };
                let content = json
                    .get("choices")
                    .and_then(|choices| choices.get(0))
                    .and_then(|choice0| choice0.get("delta"))
                    .and_then(|delta| delta.get("content"))
                    .and_then(|content| content.as_str())?;
                Some(anyhow::Ok(content.to_string()))
            } else {
                None
            }
        }))
    }
}
