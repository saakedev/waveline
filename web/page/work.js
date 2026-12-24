// The same for the part that works beside the page.
import open, { work } from '{glue}';

await open({ module_or_path: new URL('{program}', import.meta.url) });
work();
