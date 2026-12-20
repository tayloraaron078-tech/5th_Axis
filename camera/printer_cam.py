# Klipper add-on: change the printer camera's view. Goes in ~/klipper/klippy/extras/.
#
# Adds CAM_ZOOM [CAM=name] VALUE=0..400 (0 = wide, 400 = the same view as the remote's tele
# button). [printer_cam] is used when CAM is left out; [printer_cam 2] answers to CAM=2.
# The camera call runs in its own thread and failures are only reported in the console, so a
# slow, hung or unplugged camera cannot hold up Klipper or cancel a print.
import fcntl, logging, os, queue, struct, threading

VIDIOC_S_CTRL = 0xC008561C      # _IOWR('V', 28, struct v4l2_control {u32 id; s32 value})
CID_ZOOM_ABSOLUTE = 0x009A090D


def set_zoom(device, value):
    fd = os.open(device, os.O_RDWR | os.O_NONBLOCK)
    try:
        fcntl.ioctl(fd, VIDIOC_S_CTRL, struct.pack('<Ii', CID_ZOOM_ABSOLUTE, value))
    finally:
        os.close(fd)


class PrinterCam:
    def __init__(self, config):
        self.printer = config.get_printer()
        self.reactor = self.printer.get_reactor()
        self.gcode = self.printer.lookup_object('gcode')
        names = config.get_name().split(None, 1)
        self.name = names[1] if len(names) > 1 else None
        self.device = config.get('device', '/dev/printer_cam')
        self.zoom_max = config.getint('zoom_max', 400, minval=1)
        self.requests = queue.Queue()
        self.thread = None
        self.gcode.register_mux_command('CAM_ZOOM', 'CAM', self.name, self.cmd_CAM_ZOOM,
                                        desc=self.cmd_CAM_ZOOM_help)
        self.printer.register_event_handler('klippy:disconnect', self._stop)

    cmd_CAM_ZOOM_help = "Set the camera zoom: VALUE=0 is wide, the maximum is the close-up"

    def cmd_CAM_ZOOM(self, gcmd):
        value = max(0, min(self.zoom_max, gcmd.get_int('VALUE')))
        if self.thread is None:
            self.thread = threading.Thread(target=self._worker, name='printer_cam', daemon=True)
            self.thread.start()
        self.requests.put(value)

    def _stop(self):
        self.requests.put(None)

    def _worker(self):
        while True:
            value = self.requests.get()
            # Only the newest request matters if several piled up.
            while value is not None and not self.requests.empty():
                value = self.requests.get()
            if value is None:
                return
            try:
                set_zoom(self.device, value)
            except Exception as e:
                logging.warning("printer_cam: zoom %s failed: %s", value, e)
                msg = "Camera %s: could not change the view (%s)" % (self.name or "1", e)
                self.reactor.register_async_callback(
                    lambda eventtime, m=msg: self.gcode.respond_info(m))


def load_config(config):
    return PrinterCam(config)


def load_config_prefix(config):
    return PrinterCam(config)
