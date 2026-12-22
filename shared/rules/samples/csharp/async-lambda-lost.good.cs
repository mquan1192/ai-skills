using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;

namespace AsyncLambdaLostGood
{
    public static class InvoiceJobs
    {
        public static async Task RunAsync(List<string> numbers, Func<string, Task> send, CancellationToken ct)
        {
            await Parallel.ForEachAsync(numbers, ct, async (number, token) => await send(number));
            await Task.WhenAll(numbers.Select(async number => await send(number)));

            // The lambda is not async: Parallel.ForEach(numbers, async n => ...) in a comment does not count.
            Parallel.ForEach(numbers, number => Console.WriteLine("numbers.ForEach(async n => 1) " + number));
            numbers.ForEach(number => Console.WriteLine(number));
        }

        public static async Task RunLongAsync(List<string> numbers, Func<string, Task> send)
        {
            await Task.Run(async () => await send(numbers[0]));
            await Task.Factory.StartNew(() => numbers.Sort(), TaskCreationOptions.LongRunning);

            // Unwrap gives the inner task back.
            await Task.Factory.StartNew(async () =>
            {
                foreach (string number in numbers) await send(number);
            }, TaskCreationOptions.LongRunning).Unwrap();
        }

        // An own ForEach that takes a Func<..., Task> and is awaited.
        public static async Task RunInOrderAsync(OrderedList numbers, Func<string, Task> send)
        {
            await numbers.ForEach(async number => await send(number));
        }
    }

    public sealed class OrderedList(IEnumerable<string> items)
    {
        public async Task ForEach(Func<string, Task> action)
        {
            foreach (string item in items) await action(item);
        }
    }
}
