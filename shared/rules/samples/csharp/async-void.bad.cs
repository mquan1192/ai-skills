using System;
using System.Threading.Tasks;

namespace AsyncVoidBad
{
    public sealed class TicketSaver(Func<string, Task> save)
    {
        public async void Save(string ticket) // flagged
        {
            await save(ticket);
        }

        private static async void Retry<T>(Func<Task<T>> action, int times) // flagged
        {
            for (int i = 0; i < times; i++) await action();
        }

        public void Start() => Retry(async () => { await save("T-1"); return 1; }, 3);
    }
}
