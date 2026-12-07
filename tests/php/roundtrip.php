<?php

require __DIR__.'/vendor/autoload.php';

use Illuminate\Bus\BusServiceProvider;
use Illuminate\Config\Repository;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\Relation;
use Illuminate\Database\DatabaseServiceProvider;
use Illuminate\Events\EventServiceProvider;
use Illuminate\Filesystem\FilesystemServiceProvider;
use Illuminate\Foundation\Application;
use Illuminate\Queue\QueueServiceProvider;
use Illuminate\Support\Facades\Facade;
use Illuminate\View\ViewServiceProvider;
use Spatie\MediaLibrary\Conversions\FileManipulator;
use Spatie\MediaLibrary\HasMedia;
use Spatie\MediaLibrary\InteractsWithMedia;
use Spatie\MediaLibrary\MediaLibraryServiceProvider;
use Spatie\MediaLibrary\MediaCollections\Models\Media;

class Article extends Model implements HasMedia
{
    use InteractsWithMedia;

    protected $guarded = [];

    public $timestamps = false;

    public function registerMediaConversions(?Media $media = null): void
    {
        $this->addMediaConversion('thumb')->width(24)->format('png')->nonQueued()->nonOptimized();
        $this->addMediaConversion('stored')->width(30)->format('png')->nonQueued()->nonOptimized();
        $this->addMediaConversion('kept')->width(8)->keepOriginalImageFormat()->performOnCollections('kept')->nonQueued()->nonOptimized();
    }
}

function check(bool $condition, string $message): void
{
    if (! $condition) {
        throw new RuntimeException($message);
    }
}

[$script, $operation, $root] = $argv;
@mkdir($root, 0777, true);
@mkdir($root.'/originals', 0777, true);
@mkdir($root.'/derivatives', 0777, true);
@touch($root.'/database.sqlite');

$app = new Application($root);
$app->instance('config', new Repository([
    'app' => ['key' => 'base64:'.base64_encode(str_repeat('a', 32)), 'url' => 'http://localhost', 'env' => 'testing'],
    'database' => ['default' => 'sqlite', 'connections' => ['sqlite' => ['driver' => 'sqlite', 'database' => $root.'/database.sqlite', 'prefix' => '', 'foreign_key_constraints' => true]]],
    'filesystems' => ['default' => 'public', 'disks' => [
        'public' => ['driver' => 'local', 'root' => $root.'/originals', 'url' => 'http://localhost/media', 'visibility' => 'public'],
        'conversions' => ['driver' => 'local', 'root' => $root.'/derivatives', 'url' => 'http://localhost/derivatives', 'visibility' => 'public'],
    ]],
    'media-library' => array_replace(require __DIR__.'/vendor/spatie/laravel-medialibrary/config/media-library.php', [
        'disk_name' => 'public', 'image_driver' => 'gd', 'queue_conversions_by_default' => false,
        'image_optimizers' => [], 'temporary_directory_path' => $root.'/temp',
    ]),
    'queue' => ['default' => 'sync', 'connections' => ['sync' => ['driver' => 'sync']]],
    'view' => ['paths' => [], 'compiled' => $root.'/views'],
]));
Facade::setFacadeApplication($app);
foreach ([EventServiceProvider::class, FilesystemServiceProvider::class,
    DatabaseServiceProvider::class, BusServiceProvider::class,
    QueueServiceProvider::class, ViewServiceProvider::class,
    MediaLibraryServiceProvider::class] as $provider) {
    $app->register($provider);
}
$app->boot();
Facade::setFacadeApplication($app);
Relation::enforceMorphMap(['article' => Article::class]);

if ($operation === 'generate') {
    (require __DIR__.'/vendor/spatie/laravel-medialibrary/database/migrations/create_media_table.php.stub')->up();
    $schema = $app['db']->connection()->getSchemaBuilder();
    $schema->create('articles', function ($table) { $table->id(); $table->string('title'); });
    $schema->table('media', function ($table) { $table->string('credit')->default('PHP extra column'); });
    $article = Article::create(['id' => 7, 'title' => 'Shared article']);
    Article::create(['id' => 8, 'title' => 'Move destination']);
    $image = imagecreatetruecolor(96, 32);
    imagefill($image, 0, 0, imagecolorallocate($image, 30, 120, 210));
    imagepng($image, $root.'/source.png');
    $media = $article->addMedia($root.'/source.png')->preservingOriginal()
        ->withCustomProperties(['caption' => ['en' => 'Written by PHP'], 'flags' => [true, false], 'rating' => 4.5])
        ->withManipulations(['stored' => ['width' => [12], 'greyscale' => []]])
        ->storingConversionsOnDisk('conversions')->withResponsiveImages()->toMediaCollection('photos');
    $media->refresh();
    $media->generated_conversions = [...$media->generated_conversions, 'pending' => false];
    $media->manipulations = [...$media->manipulations, 'pending' => ['customOperation' => ['untouched']]];
    $media->save();
    file_put_contents($root.'/expected.json', json_encode([
        'id' => $media->id, 'original' => $media->getPathRelativeToRoot(),
        'conversion' => $media->getPathRelativeToRoot('thumb'),
        'srcset' => $media->getSrcset(), 'sha256' => hash_file('sha256', $media->getPath()),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES));
    echo "PHP v11 wrote media {$media->id}, original, PNG conversion and responsive images\n";
} elseif ($operation === 'verify') {
    $php = Article::findOrFail(7)->getFirstMedia('photos');
    check($php->getCustomProperty('caption.en') === 'Updated by Rust', 'Rust update must be visible in PHP');
    check($php->credit === 'PHP extra column', 'Extra column must survive Rust updates');
    $rust = Article::findOrFail(7)->getFirstMedia('rust');
    check($rust !== null, 'PHP must find Rust-created media through its morph relation');
    check($rust->getCustomProperty('caption.en') === 'Written by Rust', 'PHP must read nested custom properties');
    check(file_exists($rust->getPath()), 'PHP must find Rust original');
    check(file_exists($rust->getPath('thumb')), 'PHP must find Rust PNG conversion');
    check(getimagesize($rust->getPath('thumb'))[0] === 24, 'Rust conversion must be 24px');
    check(getimagesize($rust->getPath('stored'))[0] === 11, 'Stored manipulation must override the conversion definition in Rust');
    check($rust->manipulations['stored']['width'] === [11], 'PHP must read Rust manipulation arguments');
    app(FileManipulator::class)->createDerivedFiles($rust, ['stored']);
    check(getimagesize($rust->getPath('stored'))[0] === 11, 'PHP must regenerate the same persisted manipulation');
    check($rust->hasGeneratedConversion('thumb'), 'PHP must read conversion boolean');
    $responsive = $rust->responsiveImages()->files;
    check(count($responsive) > 0, 'PHP must read responsive files');
    foreach ($responsive as $image) {
        check($image->width() === 96 && $image->height() === 32, 'PHP must parse responsive dimensions');
        check(file_exists($root.'/derivatives/'.$rust->id.'/responsive-images/'.$image->fileName), 'PHP responsive file must exist');
    }
    check(str_starts_with($rust->responsiveImages()->getPlaceholderSvg(), 'data:image/svg+xml;base64,'), 'Rust must write an SVG placeholder in PHP metadata');
    $html = new DOMDocument;
    check($html->loadHTML(file_get_contents($root.'/image.html'), LIBXML_NONET), 'Rust HTML must parse');
    $images = $html->getElementsByTagName('img');
    check($images->length === 2, 'Progressive output must have one placeholder and one real image');
    check($images->item(0)->getAttribute('aria-hidden') === 'true', 'Placeholder must be hidden from assistive technology');
    check($images->item(1)->getAttribute('alt') === 'rust', 'Real image must retain its accessible name');
    $placeholder = new DOMDocument;
    check($placeholder->loadXML(base64_decode(substr($images->item(0)->getAttribute('src'), strlen('data:image/svg+xml;base64,'))), LIBXML_NONET), 'Rust SVG placeholder must be valid XML');
    check($placeholder->documentElement->localName === 'svg', 'SVG metadata must contain an SVG document');
    $colon = Article::findOrFail(7)->getFirstMedia('colons');
    check($colon->file_name === 'rust-10:30.png', 'PHP must read a Rust file name with a colon');
    check(file_exists($colon->getPath()) && file_exists($colon->getPath('thumb')), 'PHP must find Rust files with a colon in their name');
    copy($root.'/source.png', $root.'/scan 10:30.png');
    $php = Article::findOrFail(7)->addMedia($root.'/scan 10:30.png')->toMediaCollection('php-colons');
    check($php->file_name === 'scan-10:30.png', 'PHP keeps colons when sanitizing file names');
    $kept = Article::findOrFail(7)->getMedia('kept')->keyBy('file_name');
    foreach (['photo.jpeg' => 'photo-kept.jpeg', 'scan.bmp' => 'scan-kept.jpg'] as $fileName => $conversion) {
        check(basename($kept[$fileName]->getPath('kept')) === $conversion, "PHP must name the kept conversion of {$fileName} {$conversion}");
        check(file_exists($kept[$fileName]->getPath('kept')), "PHP must find the Rust kept conversion of {$fileName}");
        check(getimagesize($kept[$fileName]->getPath('kept'))['mime'] === 'image/jpeg', "The kept conversion of {$fileName} must be a JPEG");
    }
    $image = imagecreatetruecolor(96, 32);
    imagejpeg($image, $root.'/php.jpeg');
    $php = Article::findOrFail(7)->addMedia($root.'/php.jpeg')->toMediaCollection('kept');
    check(basename($php->getPath('kept')) === 'php-kept.jpeg' && file_exists($php->getPath('kept')), 'PHP must write its kept JPEG conversion');
    $plain = Article::findOrFail(7)->getFirstMedia('plain');
    $php = Article::findOrFail(7)->addMediaFromString('php')->usingFileName('php.txt')->toMediaCollection('plain');
    foreach (['manipulations', 'custom_properties', 'generated_conversions', 'responsive_images'] as $column) {
        $written = $app['db']->table('media')->whereIn('id', [$plain->id, $php->id])->orderBy('id')->pluck($column)->all();
        check($written[0] === $written[1], "Rust must encode an empty {$column} like PHP: {$written[0]} vs {$written[1]}");
    }
    $rust->file_name = 'php-renamed.png';
    $rust->setCustomProperty('php_roundtrip', true)->save();
    echo "PHP v11 read Rust row, original, conversion, responsive images and custom properties; wrote back php_roundtrip\n";
} elseif ($operation === 'verify-move') {
    check(Article::findOrFail(7)->getFirstMedia('rust') === null, 'Moved source row must be gone');
    $moved = Article::findOrFail(8)->getFirstMedia('moved');
    check($moved !== null, 'PHP must find the moved row under the new owner');
    check(file_exists($moved->getPath()), 'PHP must find the moved original');
    check(file_exists($moved->getPath('stored')), 'PHP must find the moved conversion');
    check($moved->getCustomProperty('php_roundtrip') === true, 'Move must retain custom properties');
    $plain = Article::findOrFail(7)->getFirstMedia('plain');
    $copied = Article::findOrFail(8)->getFirstMedia('copied');
    check($copied !== null && file_get_contents($copied->getPath()) === 'php', 'PHP must find the Rust copy of its media');
    foreach (['manipulations', 'custom_properties', 'generated_conversions', 'responsive_images'] as $column) {
        $written = $app['db']->table('media')->whereIn('id', [$plain->id, $copied->id])->orderBy('id')->pluck($column)->all();
        check($written[0] === $written[1], "Rust must copy an empty {$column} like PHP: {$written[0]} vs {$written[1]}");
    }
    check(Article::findOrFail(7)->getMedia('plain')->firstWhere('file_name', 'php.txt') === null, 'Moving empty PHP media must remove the source row');
    $movedPlain = Article::findOrFail(8)->getFirstMedia('moved-plain');
    check($movedPlain !== null && file_get_contents($movedPlain->getPath()) === 'php', 'PHP must find its empty media after Rust moves it');
    check($movedPlain->getCustomProperty('review.checked') === true, 'PHP must read properties saved by Rust on initially empty PHP media');
    echo "PHP v11 read Rust-moved row and files after both runtimes renamed the media\n";
} else {
    throw new InvalidArgumentException('Unknown operation');
}
