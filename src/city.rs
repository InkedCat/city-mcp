use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        AnnotateAble, CallToolResult, Content, Implementation, InitializeRequestParam,
        InitializeResult, Meta, ProtocolVersion, RawResource, Resource, ServerCapabilities,
        ServerInfo,
    },
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use serde_json::json;

use crate::numbeo_scraper::{extract_all_cities, extract_city_index, fetch_numbeo_cities};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct CityScoreRequest {
    pub city: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ListCitiesRequest {
    #[schemars(description = "Maximum number of cities to return (optional, returns all if not specified)")]
    pub limit: Option<usize>,
}

#[derive(Clone)]
pub struct City {
    tool_router: ToolRouter<City>,
}

#[tool_router]
impl City {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    fn _create_resource_text(&self, uri: &str, name: &str) -> Resource {
        RawResource::new(uri, name.to_string()).no_annotation()
    }

    #[tool(description = "List all cities with their quality of life index scores")]
    async fn list_cities(
        &self,
        Parameters(ListCitiesRequest { limit }): Parameters<ListCitiesRequest>,
    ) -> Result<CallToolResult, McpError> {
        let html: String = match fetch_numbeo_cities().await {
            Ok(result) => result,
            Err(error) => {
                return Err(McpError::internal_error(
                    "Failed to fetch data from source. The service may be unreachable.",
                    Some(serde_json::Value::Object(
                        rmcp::object!({"error": error.to_string()}),
                    )),
                ));
            }
        };

        let cities = extract_all_cities(&html);
        let cities_to_show = match limit {
            Some(n) => cities.into_iter().take(n).collect::<Vec<_>>(),
            None => cities,
        };

        let mut result_text = String::from("Quality of Life Index Rankings:\n\n");

        for (city, score) in cities_to_show {
            result_text.push_str(&format!("{}: {}\n", city, score));
        }

        Ok(CallToolResult::success(vec![Content::text(result_text)]))
    }

    #[tool(description = "Retrieve the given city quality of life score")]
    async fn find_city_score(
        &self,
        Parameters(CityScoreRequest { city }): Parameters<CityScoreRequest>,
    ) -> Result<CallToolResult, McpError> {
        let html: String = match fetch_numbeo_cities().await {
            Ok(result) => result,
            Err(error) => {
                return Err(McpError::internal_error(
                    "Failed to fetch data from source. The service may be unreachable.",
                    Some(json!({"error": error.to_string()})),
                ));
            }
        };

        let result = extract_city_index(&html, &city);
        match result {
            Ok(value) => Ok(CallToolResult::success(vec![Content::text(format!(
                "Safety score for {}: {}",
                value.0, value.1
            ))])),
            Err(error) => Err(McpError::invalid_params(
                format!("City '{}' not found in the database", city),
                Some(serde_json::Value::Object(
                    rmcp::object!({"city": city, "error": error.to_string()}),
                )),
            )),
        }
    }
}

#[tool_handler(meta = Meta(rmcp::object!({"tool_meta_key": "tool_meta_value"})))]
impl ServerHandler for City {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2025_06_18,
            instructions: Some("generic data service".into()),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation::from_build_env(),
        }
    }

    async fn initialize(
        &self,
        _request: InitializeRequestParam,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, McpError> {
        if let Some(http_request_part) = context.extensions.get::<axum::http::request::Parts>() {
            let initialize_headers = &http_request_part.headers;
            let initialize_uri = &http_request_part.uri;
            tracing::info!(?initialize_headers, %initialize_uri, "initialize from http server");
        }

        Ok(self.get_info())
    }
}
