beta: not verified. No line of this file was compiled or run, and there is no rule pack and no check command for it yet. The rules have no codes: use them as suggestions and say so in the report.

# Qt (beta)

For C++ code that uses Qt 6 (Core, Gui, Widgets, Qml). Written from the model's own knowledge: the source sets of this skill hold nothing on Qt. The rules of `cpp-lifetime.md` and `cpp-concurrency.md` still apply; this file adds what Qt changes. A project rule wins.

## Contents

`## Before you start`, `## Object ownership`, `## Signals and slots`, `## Threads and the event loop`, `## Strings and containers`, `## Build and tests`, `## Least certain`.

## Before you start

- Read the Qt version and the modules from `find_package(Qt6 …)` or the `.pro` file. Keep the project's build system (CMake or qmake).
- Read the project's Qt defines (deprecation limits, `QT_NO_CAST_FROM_ASCII` and the like): they decide which calls compile.
- Take the shape of a Qt call from the project's own code or from the headers of the installed version, not from memory. Say so when you could not check one.

## Object ownership

- A `QObject` has one owner: its parent, or a value member, or a smart pointer. Not two of them.
- A `QObject` without a parent is a value member, sits in a `std::unique_ptr`, or has a `deleteLater()` connected to the event that ends it.
- A `QObject` on the stack or held as a value member does not get a parent that can be destroyed first: the parent would call `delete` on it.
- `QObject` types are not copied. Pass and store pointers; do not put the objects themselves in a container.
- An object that may be inside one of its own slots, or that has events waiting, is ended with `deleteLater()`, not `delete`.
- A pointer to a `QObject` that another owner may delete is a `QPointer`, checked before each use.
- Some calls take ownership and some do not (a layout's `addWidget` reparents the widget; a view's `setModel` does not own the model). Read the documentation of the call; do not guess.

## Signals and slots

- Connect with member-function pointers (`&Sender::changed`, `&Receiver::onChanged`), not with the `SIGNAL()` / `SLOT()` text macros: the compiler then checks names and argument types.
- A connection to a lambda names a context object as the third argument. The connection ends with that object, and the lambda runs in its thread.
- A lambda in a connection does not capture by reference a local that ends before the signal fires. It captures `this` only when `this` is the context object.
- For an overloaded signal or slot use `qOverload<Args…>(&Class::name)`.
- A class with signals, slots or properties has `Q_OBJECT`, has `QObject` (or a class derived from it) as its first base, and sits in a file the build runs `moc` on.
- No `QCoreApplication::processEvents()` and no nested `exec()` to keep a window alive during long work: both let other slots run in the middle of yours. Move the work to a worker thread.
- Do not emit a signal while holding a mutex that a connected slot may take.

## Threads and the event loop

- Widgets, QML items and other GUI classes are used in the main thread only. A worker sends its result with a queued signal or with `QMetaObject::invokeMethod(…, Qt::QueuedConnection)`.
- A `QObject` is used in the thread it lives in. Its timers and sockets are started and stopped there.
- `moveToThread` is called from the object's current thread, on an object without a parent.
- Prefer a worker object moved to a `QThread` over a subclass of `QThread`: the slots of a `QThread` subclass run in the thread that created the `QThread` object, not in the new thread.
- A thread is asked to stop (`quit()` or `requestInterruption()`) and then joined with `wait()` before its `QThread` object is destroyed.
- An object that lives in another thread is ended with `deleteLater()`, for example connected to `QThread::finished`.
- A custom type sent through a queued connection is known to the meta-type system (`Q_DECLARE_METATYPE`, `qRegisterMetaType`). The arguments are copied.
- `Qt::BlockingQueuedConnection` between two objects of the same thread is a deadlock.

## Strings and containers

- `QString` is UTF-16. Convert at the edges by name: `QString::fromUtf8`, `toUtf8`, `fromLocal8Bit`. No implicit conversion from `const char*`.
- Text shown to the user goes through `tr()`, with `%1` placeholders and `arg()`, not through `+`.
- Qt containers share their data until one copy is changed. A range-`for` over a container that is not `const` may copy the whole container first: loop over a `const` one or over `std::as_const(c)`. Do not use `foreach` / `Q_FOREACH` in new code.
- No reference or iterator into a container is kept across a change or a copy of that container.
- In Qt 6, sizes and indexes are `qsizetype` (signed, 64 bit on 64-bit systems). Do not narrow them to `int`.
- A read-only text parameter can be a `QStringView` or `QByteArrayView`. A view is not stored.

## Build and tests

- With CMake, link the imported targets (`Qt6::Core`, `Qt6::Widgets`) and keep `AUTOMOC` on (the project may set it through `qt_standard_project_setup()`); do not add include paths by hand.
- A link error "undefined reference to vtable" after adding `Q_OBJECT` most often means `moc` did not run on the file: run the build's configure step again before changing code.
- Use the project's tests (Qt Test with `QSignalSpy`, or its own framework). A GUI test on a machine without a display needs the `offscreen` platform plugin (`QT_QPA_PLATFORM=offscreen`).
- Run `clazy` only if the project already has it.

## Least certain

Check these against the documentation of the project's Qt version before relying on them: which calls take ownership; the behaviour of `deleteLater()` when no event loop runs in the object's thread; whether `qt_standard_project_setup()` exists in the project's version; any call this file names that the project's deprecation defines may hide.
