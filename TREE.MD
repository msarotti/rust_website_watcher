# Project Structure

This file provides an overview of the project's directory structure and the purpose of its main components.

## Tree

```text
.
├── Agents.MD           # Documentation regarding agents
├── Cargo.lock          # Rust dependency lock file
├── Cargo.toml          # Rust project configuration and dependencies
├── Dockerfile          # Docker container configuration
├── RELEASE.MD          # Release notes and deployment information
└── src
    ├── fuel             # Fuel module/sub-project
    │   ├── src          # Fuel-specific logic (client, handlers, models)
    │   ├── style        # Fuel-specific CSS
    │   └── template     # Fuel-specific HTML templates
    ├── styles           # Global CSS styles
    │   ├── base.css
    │   ├── home.css
    │   └── nav.css
    ├── web_checker      # Web Checker module/sub-project
    │   ├── src          # Web checker logic (checker, handlers)
    │   ├── style        # Web checker-specific CSS
    │   └── template     # Web checker HTML templates
    ├── keep             # Keep module/sub-project
    │   ├── src          # Keep logic (handlers)
    │   ├── style        # Keep-specific CSS
    │   └── template     # Keep HTML templates
    ├── home.html        # Main HTML entry point
    ├── main.rs          # Main application entry point
    ├── nav.js           # Navigation JavaScript logic
    ├── rest.rs          # REST API implementation
    └── server.rs        # Server implementation logic
```

## Component Descriptions

### Root Directory
- **Agents.MD**: Documentation related to the agents used within the system.
- **Cargo.toml / Cargo.lock**: Configuration and lock files for the Rust package manager.
- **Dockerfile**: Instructions for building a Docker image for the application.
- **RELEASE.MD**: Information about project releases and versions.

### Source Directory (`src/`)
The `src` directory contains the core logic of the application, organized by functionality.

#### Core Logic
- **main.rs**: The primary entry point of the Rust application.
- **server.rs**: Handles the underlying server setup and lifecycle.
- **rest.rs**: Defines the RESTful API endpoints and their associated logic.
- **home.html**: The primary user interface file for the web application.
- **nav.js**: Client-side JavaScript for handling navigation.

#### Styles (`src/styles/`)
Contains global CSS files used across the entire application to maintain a consistent look and feel.

#### Fuel Module (`src/fuel/`)
A dedicated module for the "fuel" functionality.
- **src/**: Contains the backend logic for the fuel component, including data models, request handlers, and client-side interactions.
- **style/**: CSS specific to the fuel component.
- **template/**: HTML templates specifically for the fuel component.

#### Web Checker Module (`src/web_checker/`)
A dedicated module for the "web checker" functionality.
- **src/**: Contains the core logic for performing web checks, including specialized handlers and the checker engine.
- **style/**: CSS specific to the web checker component.
- **template/**: HTML templates for the web checker interface.

#### Keep Module (`src/keep/`)
A dedicated module for the "keep" functionality.
- **src/**: Contains the backend logic for the keep component.
- **style/**: CSS specific to the keep component.
- **template/**: HTML templates specifically for the keep component.
