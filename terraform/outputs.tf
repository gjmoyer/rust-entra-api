output "resource_group_name" {
  description = "Resource group that contains the workload."
  value       = azurerm_resource_group.main.name
}

output "acr_name" {
  description = "Azure Container Registry name."
  value       = azurerm_container_registry.main.name
}

output "acr_login_server" {
  description = "Azure Container Registry login server."
  value       = azurerm_container_registry.main.login_server
}

output "container_app_name" {
  description = "Container App name."
  value       = azurerm_container_app.api.name
}

output "api_base_url" {
  description = "Public HTTPS base URL of the API."
  value       = "https://${azurerm_container_app.api.ingress[0].fqdn}"
}
