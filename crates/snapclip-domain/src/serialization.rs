use crate::project::ProjectWire;
use crate::{DomainError, Project};

pub fn to_json(project: &Project) -> Result<String, DomainError> {
    project.validate()?;
    Ok(serde_json::to_string_pretty(project)?)
}

pub fn from_json(json: &str) -> Result<Project, DomainError> {
    let wire: ProjectWire = serde_json::from_str(json)?;
    Project::from_wire(wire)
}
