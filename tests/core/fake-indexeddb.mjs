// The small part of IndexedDB that the library uses, with switches for the ways it fails.
// Transactions finish by themselves once no request is waiting, and undo their work when they abort.
const later = work => setTimeout(work, 0);

class Request {
  result = undefined;
  error = null;
  onsuccess = null;
  onerror = null;
}

class Transaction {
  error = null;
  oncomplete = null;
  onabort = null;
  #waiting = 0;
  #isOver = false;

  constructor(database, names, mode) {
    this.database = database;
    this.names = names;
    this.mode = mode;
    this.before = new Map(names.map(name => [name, new Map(database.stores.get(name))]));
    later(() => this.#settle());
  }

  objectStore(name) {
    if (!this.names.includes(name)) throw new DOMException(`No ${name} here`, 'NotFoundError');
    const { records, keyPath } = { records: this.database.stores.get(name), keyPath: this.database.keyPaths.get(name) };
    const change = work => {
      if (this.mode !== 'readwrite') throw new DOMException('Read only', 'ReadOnlyError');
      return this.#ask(work);
    };
    return {
      get: key => this.#ask(() => records.get(key)),
      getAll: () => this.#ask(() => [...records.keys()].sort().map(key => records.get(key))),
      getAllKeys: () => this.#ask(() => [...records.keys()].sort()),
      put: (value, key) => {
        // Files and blobs are shared, all else is copied, and functions are refused.
        const copy = value instanceof Blob ? value : structuredClone(value);
        this.database.puts.push([name, keyPath ? value[keyPath] : key]);
        if (value instanceof Blob && this.database.factory.onlyBytes) this.refusal = new DOMException('Error preparing Blob/File data to be stored in object store', 'UnknownError');
        return change(() => { records.set(keyPath ? value[keyPath] : key, copy); });
      },
      delete: key => change(() => { records.delete(key); }),
      clear: () => change(() => { records.clear(); }),
    };
  }

  abort(error = null) {
    if (this.#isOver) return;
    this.#isOver = true;
    this.error = error;
    for (const [name, records] of this.before) {
      const store = this.database.stores.get(name);
      store.clear();
      for (const [key, value] of records) store.set(key, value);
    }
    later(() => this.onabort?.());
  }

  #ask(work) {
    if (this.#isOver) throw new DOMException('Finished', 'TransactionInactiveError');
    const request = new Request();
    this.#waiting++;
    later(() => {
      if (this.#isOver) return;
      request.result = work();
      request.onsuccess?.();
      this.#waiting--;
      later(() => this.#settle());
    });
    return request;
  }

  #settle() {
    if (this.#isOver || this.#waiting) return;
    const { factory } = this.database;
    if (this.refusal) return this.abort(this.refusal);
    if (this.mode === 'readwrite' && factory.breaks?.(this.names)) return this.abort(new DOMException('Broken', 'UnknownError'));
    if (this.mode === 'readwrite' && this.database.size() > factory.room) return this.abort(new DOMException('Full', 'QuotaExceededError'));
    this.#isOver = true;
    this.oncomplete?.();
  }
}

class Database {
  stores = new Map();
  keyPaths = new Map();
  // Every put, as [store, key].
  puts = [];

  constructor(factory) {
    this.factory = factory;
  }

  createObjectStore(name, { keyPath = null } = {}) {
    this.stores.set(name, new Map());
    this.keyPaths.set(name, keyPath);
  }

  transaction(names, mode = 'readonly') {
    if (this.isClosed) throw new DOMException('Closed', 'InvalidStateError');
    return new Transaction(this, [names].flat(), mode);
  }

  size() {
    return [...this.stores.values()].flatMap(store => [...store.values()]).reduce((sum, value) => sum + (value instanceof Blob ? value.size : 0), 0);
  }

  close() { this.isClosed = true; }
}

export class FakeIndexedDB {
  databases = new Map();
  // How many bytes of files fit.
  room = Infinity;
  // True for a private window in Safari, which refuses files and blobs.
  onlyBytes = false;
  // Called with the store names of a write; true makes it fail.
  breaks = null;
  // 'blocked' makes opening throw, 'refused' makes it fail, 'silent' never answers.
  mood = '';

  open(name) {
    if (this.mood === 'blocked') throw new DOMException('Not allowed', 'SecurityError');
    const request = new Request();
    if (this.mood === 'silent') return request;
    later(() => {
      if (this.mood === 'refused') {
        request.error = new DOMException('Not in a private window', 'InvalidStateError');
        return request.onerror?.();
      }
      const isNew = !this.databases.has(name);
      if (isNew) this.databases.set(name, new Database(this));
      request.result = this.databases.get(name);
      request.result.isClosed = false;
      if (isNew) request.onupgradeneeded?.();
      request.onsuccess?.();
    });
    return request;
  }
}
