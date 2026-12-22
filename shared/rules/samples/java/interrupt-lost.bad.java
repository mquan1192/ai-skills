import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Future;

class TicketWorker {
    static void pause() {
        try {
            Thread.sleep(100);
        } catch (InterruptedException e) { // flagged
        }
    }

    static String next(BlockingQueue<String> tickets) {
        try {
            return tickets.take();
        } catch (final InterruptedException e) { // flagged
            System.err.println("interrupted while waiting: " + e);
            return null;
        }
    }

    static String result(Future<String> ticket) {
        try {
            return ticket.get();
        } catch (InterruptedException | ExecutionException e) { // flagged
            throw new IllegalStateException("no ticket", e);
        }
    }
}
