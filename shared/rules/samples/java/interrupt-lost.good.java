import java.util.concurrent.BlockingQueue;

class TicketWorker {
    static void pause() {
        try {
            Thread.sleep(100);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    static String next(BlockingQueue<String> tickets) throws InterruptedException {
        try {
            return tickets.take();
        } catch (InterruptedException e) {
            System.err.println("stopped"); // catch (InterruptedException e) { }
            throw e;
        }
    }

    static String nextUninterruptibly(BlockingQueue<String> tickets) {
        boolean interrupted = false;
        try {
            while (true) {
                try {
                    return tickets.take();
                } catch (InterruptedException e) {
                    interrupted = true;
                }
            }
        } finally {
            if (interrupted) {
                Thread.currentThread().interrupt();
            }
        }
    }

    static void loop(BlockingQueue<String> tickets) {
        while (true) {
            try {
                System.out.println(tickets.take());
            } catch (InterruptedException e) {
                return; // the thread ends here
            }
        }
    }

    static String help() {
        return "catch (InterruptedException e) { }";
    }
}
