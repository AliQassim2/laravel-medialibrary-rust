use spatie_medialibrary::service_provider;

fn main() -> std::process::ExitCode {
    laravel::Application::configure()
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .create()
        .run()
}
