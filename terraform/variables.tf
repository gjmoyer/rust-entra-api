variable "prefix" {
  description = "Short lowercase prefix used in Azure resource names."
  type        = string
  default     = "rustentraapi"

  validation {
    condition     = can(regex("^[a-z0-9]{3,16}$", var.prefix))
    error_message = "prefix must be 3-16 lowercase letters or digits."
  }
}

variable "environment" {
  description = "Environment name used in resource names and tags."
  type        = string
  default     = "dev"
}

variable "location" {
  description = "Azure region for the workload."
  type        = string
  default     = "eastus2"
}

variable "image_tag" {
  description = "Container image tag to deploy."
  type        = string
  default     = "latest"
}

variable "tenant_id" {
  description = "Microsoft Entra tenant ID."
  type        = string
}

variable "api_client_id" {
  description = "Application (client) ID of the API app registration."
  type        = string
}

variable "deploy_principal_id" {
  description = "Service principal object ID of the GitHub Actions deployment identity."
  type        = string
}

variable "state_storage_account_id" {
  description = "Resource ID of the storage account that holds Terraform state."
  type        = string
}
