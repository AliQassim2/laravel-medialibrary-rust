use spatie_medialibrary::MediaServiceProvider;

fn main() -> std::process::ExitCode {
    laravel::Application::configure()
        .with_providers(|providers| {
            providers.add(MediaServiceProvider);
        })
        .create()
        .run()
}
