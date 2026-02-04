# Rusty Monitor
Rusty Monitor is a highly configurable command line interface tool that allows you to send both the latest version of a file and metadata about the file to a remote machine. Rusty Monitor is capable of handling large files, encryption using TLS and limit read/send speeds for environments with limited memory and bandwidth.

Whilst this document uses a windows executable version of Rusty Monitor, the program and all examples provided will work the same in MacOS and Linux operating systems.

The executable will typically be run as follows:
\
`.\rusty-monitor.exe [OPTIONS] <COMMAND> [OPTIONS]`

There are two modes that Rusty Monitor can be in:
1. `monitor` mode: Monitors for file changes and send them to a listener.
2. `listen` mode: Listens and stores incoming data from a monitor.

You can use the `--help` option whenever you need help understanding available options. To read the default options for all configurations, use the command:\
`.\rusty-monitor.exe config create --help`

## Configuration
Rusty Monitor supports a wide range of configuration options for the end user that can be passed to the executable as options or stored within a configuration file that the executable will read. Note that there is an precedence to the configurations:
1. Default configurations: These are the default configuration options used by the executable. These will be overridden by the configuration file.
2. Configuration file: These are configuration options stored inside a configuration file. These will be overridden by options passed to the executable.
3. Options to the executable: These are configuration options passed to the executable by the end user and will override all other configurations.

### No Configuration File
If you simply want to test Rusty Monitor or use it without a configuration file, you can! Simply pass the `--no-config` option to the executable before specifying the mode command. For example, to use listen mode on the default port and store incoming files in the default location without any encryption:\
`.\rusty-monitor.exe --no-config listen`

You may still pass options to the executable to configure its behaviour. For example, to store incoming files inside a folder titled *mystore* and listen on port *8000*:\
`.\rusty-monitor.exe --no-config listen --storage mystore --port 8000`

Similarly, to create a monitor that is reading and sending files titled *myfile1*, *myfile2* and *myfile3* to port *8000* at *2* bytes every *500* milliseconds:\
`.\rusty-monitor.exe --no-config monitor --monitor myfile1 myfile2 myfile3 --port 8000 --buffer-size-bytes 2 --sending-delay-ms 500`

### Using a Configuration File
To reuse the same configuration without typing it out or using it across multiple executables, you will want to create a configuration file. Note that the **configuration file looks the same (contains the same options) for both listen and monitor modes** but different options will be used by different modes. To see what options are used by the different modes, use the `--help` option after passing either `listen` or `monitor` to the executable.

Begin by creating a configuration file using the `config create` command to generate a configuration file with the default configurations. Note that you can specify options to the executable `config create` command to overwrite the default configuration:\
`.\rusty-monitor.exe config create` or `.\rusty-monitor.exe --config <path/to/configuration> config create` to specify the configuration file location and name.

To modify the configuration you can either open the configuration file with a text editor or use  the `config modify` command and provide it with the configuration you wish to modify. In this example we are modifying what is being monitored:

`.\rusty-monitor.exe config modify --add-monitoring myfile1 myfile2 myfile3`\
`.\rusty-monitor.exe config modify --remove-monitoring myfile2 myfile3`

## Monitoring and Listening Basics
To achieve the most basic form of monitoring through the loop back address (sending the monitored file to yourself), you can simply place the executable in the same directory as the file you want to monitor and run the following command, replacing `myfile` with the file you wish to monitor.\
`.\rusty-monitor.exe --no-config monitor --monitor myfile`

Next execute the following command to begin listening on the loop back address.\
`.\rusty-monitor.exe --no-config listen`

By default, all files by default will be sent and received on port *7225* and stored inside a folder titled *listener*. This can be modified by passing options to the executable or changing the configuration file.

## Advanced Usage

### Limited Memory and Bandwidth Environments
#### Buffer Size
A limitation on the buffer size can be applied to the monitor and listener to increase or decrease memory usage by Rusty Monitor. By default a monitor will read and send the metadata to a listener first and then begin reading and sending each monitored file at *64* kilobytes (KBs) at a time. Each time fills the 64KB read buffer, it will send that 64KBs over to the listener before reading the next 64KBs. The listener on the other hand will by default only receive 64KBs at a time and when that receiving buffer is full, it will write down the buffer in a file with the *.part* extension before receiving the next 64KBs. **Note that the buffer size of the monitor and listener do not need to be the same.**

In some environments you may be have more or less memory available to send and receive more than 64KBs at a time. In the example below we use the `--buffer-size-bytes` option to set the buffer size of the monitor to 1KBs:\
`.\rusty-monitor.exe --no-config monitor --monitor myfile --buffer-size-bytes 1000`

#### Delay
A delay in milliseconds can be applied to the monitor between reading and sending the next buffer size to the listener to reduce bandwidth usage. In the example below we use the `--sending-delay-ms` option to send 1KB every 1 second:\
`.\rusty-monitor.exe --no-config monitor --monitor myfile --buffer-size-bytes 1000 --sending-delay-ms 1000`

### TLS Encryption
All data send and received by Rusty Monitor is **unencrypted by default**. However, Rusty Monitor is capable of handling TLS encryption and generating self-signed certificates.

To generate a self-signed certificate you can use the following command:\
`.\rusty-monitor.exe config gen-cert`\
Note that you can use the `--sans` option to specify subject alternative names if required.

Once the private key and certificate are generated, you can provide them to the executable either via options or by modifying the existing configuration file using the modify command. The listener will need both the certificate and private key but the monitor will only need the certificate.\
* `.\rusty-monitor.exe config modify --certificate listener.crt --key listener.key`
* `.\rusty-monitor.exe --no-config listen --certificate listener.crt --key listener.key`
* `.\rusty-monitor.exe --no-config monitor --certificate listener.crt`

If a connection is made by the listener configured to use TLS encryption by a monitor without TLS encryption, then the listener will close the connection.

### Files That Change Rapidly
In some environments files may be written to quickly. This can create a problem where only a partially written to file is sent to a listener. To avoid sending partial files to the listener, a monitor will check if a file size has changed in the last *30* seconds by default and if it has, it will wait *30* milliseconds again before checking the same file again. It will do this up to *100* times by default before moving onto the next file it is monitoring (3 seconds total).

This delay between file size/change checks and the upper bound on checks per file can be configured using the `--file-change-checker-ms` and `--file-change-checker-limit` options respectively. For example, to wait 500 milliseconds between checks and check at most 5 times per file:\
`.\rusty-monitor.exe --no-config monitor --monitor myfile1 myfile2 myfile3 --file-change-checker-ms 500 --file-change-checker-limit 5`

### Sending Only Metadata
For some use cases you may only want to track changes made to the files being monitored and not send the contents of the files themselves. To do this, use the `--meta-only` option in `monitor` mode:\
`.\rusty-monitor.exe --no-config monitor --monitor myfile --meta-only`