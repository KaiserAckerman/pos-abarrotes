//! Llamadas a la API de Mercado Pago para la terminal Point (API de Orders).
//!
//! Documentación: <https://www.mercadopago.com.mx/developers/es/docs/mp-point/overview>
//!
//! - `GET  /users/me`: revisar que la credencial sirve y de qué cuenta es.
//! - `GET  /terminals/v1/list`: terminales de la cuenta.
//! - `PATCH /terminals/v1/setup`: modo de la terminal (`PDV` = conectada al
//!   programa, `STANDALONE` = cobra sola).
//! - `POST /v1/orders`: mandar un cobro a la terminal.
//! - `GET  /v1/orders/{id}`: preguntar cómo va (no hay webhooks: no hay
//!   servidor público, D6).
//! - `POST /v1/orders/{id}/cancel`: cancelar antes de que el cliente pague.
//! - `POST /v1/orders/{id}/events`: simular el pago (solo credenciales de
//!   prueba y la terminal virtual).
//!
//! El Access Token solo vive en Rust y nunca llega a la interfaz.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

const BASE_URL: &str = "https://api.mercadopago.com";

/// Lo que puede salir mal al hablar con Mercado Pago.
#[derive(Debug)]
pub enum ApiError {
    /// No se pudo conectar: la petición no salió (sin internet).
    NotSent(String),
    /// Se mandó pero no llegó respuesta (se cortó o tardó demasiado): no se
    /// sabe si Mercado Pago la recibió.
    NoAnswer(String),
    /// La credencial no sirve o no tiene permiso.
    Unauthorized,
    /// Mercado Pago contestó con un error.
    Rejected { status: u16, body: String },
}

impl ApiError {
    /// ¿Fue un problema de conexión (y no una respuesta de Mercado Pago)?
    pub fn is_offline(&self) -> bool {
        matches!(self, ApiError::NotSent(_) | ApiError::NoAnswer(_))
    }

    /// Mensaje para la persona que cobra.
    pub fn friendly(&self) -> String {
        match self {
            ApiError::NotSent(_) | ApiError::NoAnswer(_) => {
                "No hay conexión con Mercado Pago. Revisa el internet de la computadora. Si urge, cobra directo en la terminal y márcalo aquí como \"Tarjeta (manual)\".".into()
            }
            ApiError::Unauthorized => {
                "Mercado Pago no aceptó la credencial (Access Token). Revísala en Configuración, Mercado Pago.".into()
            }
            ApiError::Rejected { status, body } => {
                let message = serde_json::from_str::<serde_json::Value>(body)
                    .ok()
                    .and_then(|v| {
                        v.get("message")
                            .or_else(|| v.pointer("/errors/0/message"))
                            .and_then(|m| m.as_str())
                            .map(str::to_string)
                    })
                    .unwrap_or_default();
                if message.is_empty() {
                    format!("Mercado Pago no aceptó la operación (código {status}).")
                } else {
                    format!("Mercado Pago no aceptó la operación (código {status}): {message}")
                }
            }
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::NotSent(e) => write!(f, "sin conexión: {e}"),
            ApiError::NoAnswer(e) => write!(f, "sin respuesta: {e}"),
            ApiError::Unauthorized => write!(f, "credencial rechazada"),
            ApiError::Rejected { status, body } => write!(f, "HTTP {status}: {body}"),
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Cuenta dueña de la credencial.
#[derive(Debug, Clone, Deserialize)]
pub struct Account {
    pub id: i64,
    #[serde(default)]
    pub nickname: Option<String>,
}

/// Una terminal Point de la cuenta.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Terminal {
    /// `MODELO__NUMERODESERIE`, por ejemplo `NEWLAND_N950__N950NCB801293324`.
    pub id: String,
    /// `PDV` (conectada a un programa), `STANDALONE` (cobra sola) o `UNDEFINED`.
    #[serde(default, alias = "operating_mode")]
    pub operating_mode: Option<String>,
    #[serde(default, alias = "store_id")]
    pub store_id: Option<String>,
    #[serde(default, alias = "external_pos_id")]
    pub external_pos_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TerminalList {
    data: TerminalData,
}
#[derive(Debug, Deserialize)]
struct TerminalData {
    #[serde(default)]
    terminals: Vec<Terminal>,
}

/// Una orden (cobro) de Mercado Pago, solo con lo que usa el programa.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Order {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub status_detail: Option<String>,
    #[serde(default)]
    pub transactions: Transactions,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Transactions {
    #[serde(default)]
    pub payments: Vec<OrderPayment>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct OrderPayment {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub status_detail: Option<String>,
    #[serde(default)]
    pub payment_method: Option<PaymentMethod>,
    #[serde(default)]
    pub card: Option<Card>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct PaymentMethod {
    /// `visa`, `master`, `debvisa`…
    #[serde(default)]
    pub id: Option<String>,
    /// `credit_card`, `debit_card`…
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub installments: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Card {
    #[serde(default)]
    pub last_digits: Option<String>,
}

impl Order {
    pub fn payment(&self) -> Option<&OrderPayment> {
        self.transactions.payments.first()
    }
}

/// 12345 → "123.45" (Mercado Pago recibe el monto como texto con punto).
pub fn amount_text(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// Cuerpo de `POST /v1/orders` para cobrar en la terminal.
pub fn order_body(external_reference: &str, terminal_id: &str, amount_cents: i64) -> serde_json::Value {
    json!({
        "type": "point",
        "external_reference": external_reference,
        "description": "Venta",
        "transactions": { "payments": [ { "amount": amount_text(amount_cents) } ] },
        "config": { "point": { "terminal_id": terminal_id } }
    })
}

pub struct Client {
    http: reqwest::Client,
    token: String,
}

fn new_key() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl Client {
    pub fn new(token: &str) -> ApiResult<Self> {
        // El actualizador usa la misma configuración de TLS (rustls con ring).
        // Si ya hay una instalada, esto no hace nada.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("pos-abarrotes/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ApiError::NotSent(e.to_string()))?;
        Ok(Self { http, token: token.trim().to_string() })
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> ApiResult<(u16, String)> {
        let res = req.bearer_auth(&self.token).send().await.map_err(|e| {
            if e.is_connect() || e.is_builder() {
                ApiError::NotSent(e.to_string())
            } else {
                ApiError::NoAnswer(e.to_string())
            }
        })?;
        let status = res.status().as_u16();
        let body = res.text().await.map_err(|e| ApiError::NoAnswer(e.to_string()))?;
        match status {
            200..=299 => Ok((status, body)),
            401 | 403 => {
                tracing::warn!(status, %body, "Mercado Pago rechazó la credencial");
                Err(ApiError::Unauthorized)
            }
            _ => {
                tracing::warn!(status, %body, "Mercado Pago contestó con error");
                Err(ApiError::Rejected { status, body })
            }
        }
    }

    fn parse<T: serde::de::DeserializeOwned>(status: u16, body: &str) -> ApiResult<T> {
        serde_json::from_str(body).map_err(|e| {
            tracing::warn!(%e, %body, "respuesta de Mercado Pago que no se entendió");
            ApiError::Rejected { status, body: body.to_string() }
        })
    }

    pub async fn me(&self) -> ApiResult<Account> {
        let (status, body) = self.send(self.http.get(format!("{BASE_URL}/users/me"))).await?;
        Self::parse(status, &body)
    }

    pub async fn terminals(&self) -> ApiResult<Vec<Terminal>> {
        let (status, body) = self
            .send(self.http.get(format!("{BASE_URL}/terminals/v1/list?limit=50&offset=0")))
            .await?;
        Ok(Self::parse::<TerminalList>(status, &body)?.data.terminals)
    }

    /// `PDV` (conectada al programa) o `STANDALONE` (cobra sola).
    pub async fn set_mode(&self, terminal_id: &str, mode: &str) -> ApiResult<()> {
        let body = json!({ "terminals": [ { "id": terminal_id, "operating_mode": mode } ] });
        self.send(self.http.patch(format!("{BASE_URL}/terminals/v1/setup")).json(&body)).await?;
        Ok(())
    }

    /// Manda el cobro a la terminal. Con la misma `external_reference` (que
    /// también es la llave de idempotencia) Mercado Pago regresa la misma
    /// orden en lugar de crear otra: así se puede repetir sin cobrar doble.
    pub async fn create_order(&self, external_reference: &str, terminal_id: &str, amount_cents: i64) -> ApiResult<(Order, String)> {
        let body = order_body(external_reference, terminal_id, amount_cents);
        let (status, text) = self
            .send(
                self.http
                    .post(format!("{BASE_URL}/v1/orders"))
                    .header("X-Idempotency-Key", external_reference)
                    .json(&body),
            )
            .await?;
        Ok((Self::parse(status, &text)?, text))
    }

    pub async fn get_order(&self, order_id: &str) -> ApiResult<(Order, String)> {
        let (status, text) = self.send(self.http.get(format!("{BASE_URL}/v1/orders/{order_id}"))).await?;
        Ok((Self::parse(status, &text)?, text))
    }

    /// Pide cancelar. Si la orden ya está en la terminal, Mercado Pago
    /// contesta 202 y la cancela después (hay que seguir preguntando).
    /// Regresa la orden si vino en la respuesta.
    pub async fn cancel_order(&self, order_id: &str) -> ApiResult<(u16, Option<Order>)> {
        let (status, text) = self
            .send(
                self.http
                    .post(format!("{BASE_URL}/v1/orders/{order_id}/cancel"))
                    .header("X-Idempotency-Key", new_key())
                    .header("x-allow-cancelable-status", "at_terminal"),
            )
            .await?;
        Ok((status, serde_json::from_str(&text).ok()))
    }

    /// Simula lo que haría el cliente en la terminal (solo pruebas).
    pub async fn simulate(&self, order_id: &str, status: &str) -> ApiResult<()> {
        let body = if status == "processed" {
            json!({ "status": "processed", "payment_method_type": "debit_card", "payment_method_id": "debvisa", "status_detail": "accredited" })
        } else if status == "failed" {
            json!({ "status": "failed", "payment_method_type": "credit_card", "payment_method_id": "visa", "status_detail": "insufficient_amount" })
        } else {
            json!({ "status": status })
        };
        self.send(self.http.post(format!("{BASE_URL}/v1/orders/{order_id}/events")).json(&body)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_go_as_text_with_two_decimals() {
        assert_eq!(amount_text(8500), "85.00");
        assert_eq!(amount_text(1), "0.01");
        assert_eq!(amount_text(123_456), "1234.56");
    }

    #[test]
    fn order_body_has_what_point_needs() {
        let b = order_body("pos-abc", "NEWLAND_N950__SBX0000001", 2550);
        assert_eq!(b["type"], "point");
        assert_eq!(b["external_reference"], "pos-abc");
        assert_eq!(b["transactions"]["payments"][0]["amount"], "25.50");
        assert_eq!(b["config"]["point"]["terminal_id"], "NEWLAND_N950__SBX0000001");
    }

    #[test]
    fn reads_an_approved_order() {
        let body = r#"{
            "id": "ORD01JQ4S4KY8HWQ6NA5PXB65B3D3", "type": "point", "external_reference": "pos-1",
            "status": "processed", "status_detail": "accredited",
            "transactions": { "payments": [ {
                "id": "PAY01JQ4S4KY8HWQ6NA5PXB65B3D3", "amount": "25.50", "status": "processed",
                "status_detail": "accredited",
                "payment_method": { "id": "master", "type": "credit_card", "installments": 1 },
                "card": { "first_digits": "503143", "last_digits": "6351" }
            } ] }
        }"#;
        let o: Order = serde_json::from_str(body).unwrap();
        assert_eq!(o.status, "processed");
        let p = o.payment().unwrap();
        assert_eq!(p.id.as_deref(), Some("PAY01JQ4S4KY8HWQ6NA5PXB65B3D3"));
        assert_eq!(p.payment_method.as_ref().unwrap().kind.as_deref(), Some("credit_card"));
        assert_eq!(p.card.as_ref().unwrap().last_digits.as_deref(), Some("6351"));
    }

    #[test]
    fn reads_a_new_order_without_payment_details() {
        let o: Order = serde_json::from_str(r#"{"id":"ORD1","status":"created"}"#).unwrap();
        assert_eq!(o.status, "created");
        assert!(o.payment().is_none());
    }

    #[test]
    fn reads_the_terminal_list() {
        let body = r#"{"data":{"terminals":[{"id":"NEWLAND_N950__N950NCB801293324","pos_id":47792476,
            "store_id":"47792478","external_pos_id":"SUC0101POS","operating_mode":"PDV"}]},
            "paging":{"total":1,"offset":0,"limit":50}}"#;
        let list: TerminalList = serde_json::from_str(body).unwrap();
        assert_eq!(list.data.terminals.len(), 1);
        assert_eq!(list.data.terminals[0].operating_mode.as_deref(), Some("PDV"));
        assert_eq!(list.data.terminals[0].store_id.as_deref(), Some("47792478"));
    }

    #[test]
    fn friendly_messages() {
        assert!(ApiError::NotSent("x".into()).friendly().contains("Tarjeta (manual)"));
        let e = ApiError::Rejected { status: 400, body: r#"{"errors":[{"message":"terminal not found"}]}"#.into() };
        assert!(e.friendly().contains("terminal not found"));
        let e = ApiError::Rejected { status: 500, body: "".into() };
        assert_eq!(e.friendly(), "Mercado Pago no aceptó la operación (código 500).");
    }
}
