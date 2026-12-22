using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;

namespace AsyncLambdaLostBad
{
    public static class InvoiceJobs
    {
        public static void Run(List<string> numbers, Func<string, Task> send, CancellationToken ct)
        {
            Parallel.ForEach(numbers, async number => await send(number)); // flagged
            var options = new ParallelOptions { MaxDegreeOfParallelism = 4, CancellationToken = ct };
            Parallel.ForEach<string>( // flagged
                numbers,
                options,
                async (number, state) => await send(number));
            Parallel.ForEach(numbers, new ParallelOptions { CancellationToken = ct }, async n => await send(n)); // flagged
            Parallel.For(0, numbers.Count, async i => await send(numbers[i])); // flagged
            numbers.ForEach(async number => await send(number)); // flagged
            numbers.Where(n => n.Length > 0).ToList().ForEach(n => send(n).Wait(ct));
        }

        public static async Task RunLongAsync(List<string> numbers, Func<string, Task> send)
        {
            await Task.Factory.StartNew(async () => await send(numbers[0])); // flagged
            Task all = Task.Factory.StartNew(async () => // flagged
            {
                foreach (string number in numbers) await send(number);
            }, TaskCreationOptions.LongRunning);
            await all;
        }
    }
}
