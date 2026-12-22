using System;
using System.Threading.Tasks;

namespace AsyncVoidGood
{
    public class SaveEventArgs(string ticket) : EventArgs { public string Ticket { get; } = ticket; }

    public class TicketForm(Func<string, Task> save)
    {
        public event EventHandler? Failed;

        // An event handler has to return void; it catches its own errors.
        private async void OnSaveClicked(object? sender, SaveEventArgs e)
        {
            try { await SaveAsync(e.Ticket); }
            catch (Exception) { Failed?.Invoke(this, EventArgs.Empty); }
        }

        protected virtual async void OnClosing(SaveEventArgs e) => await SaveAsync(e.Ticket);

        // "async void Save(string ticket)" in a string or a comment is not code.
        public async Task SaveAsync(string ticket) => await save(ticket + " async void Save(");

        public EventHandler<SaveEventArgs> Handler => OnSaveClicked;

        public void Close() => OnClosing(new SaveEventArgs("T-1"));
    }

    public sealed class SaveCommand(Func<Task> action)
    {
        // The shape of a UI command: the interface fixes the void result.
        public async void Execute(object? parameter) => await action();
    }
}
